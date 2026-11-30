use super::runtime::PlaybackRuntime;
use crate::storage::validate_remote_url;
use reqwest::{
    Client, Method,
    header::{
        ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG,
        LAST_MODIFIED, RANGE,
    },
    redirect::Policy,
};
use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{
    Manager, UriSchemeContext, UriSchemeResponder, Wry,
    http::{
        Response, StatusCode,
        header::{ACCESS_CONTROL_ALLOW_ORIGIN, ALLOW},
    },
};

pub const MEDIA_PROTOCOL: &str = "strmusic-media";
const MAX_ENTRIES: usize = 64;
const MAX_TOKEN_CHARS: usize = 80;
const MAX_MEDIA_BYTES: u64 = 128 * 1024 * 1024;
const ENTRY_TTL_SECONDS: u64 = 4 * 60 * 60;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;

struct MediaEntry {
    remote_url: String,
    expires_at: u64,
}

#[derive(Default)]
pub struct MediaRegistry {
    entries: Mutex<HashMap<String, MediaEntry>>,
    sequence: AtomicU64,
}

impl MediaRegistry {
    pub fn register(&self, url: &str) -> Result<String, String> {
        let url = validate_remote_url(url)
            .map_err(|error| error.to_string())?
            .to_string();
        let now = unix_seconds();
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| "播放地址缓存已损坏".to_owned())?;
        entries.retain(|_, entry| entry.expires_at > now);
        if entries.len() >= MAX_ENTRIES
            && let Some(oldest) = entries
                .iter()
                .min_by_key(|(_, entry)| entry.expires_at)
                .map(|(token, _)| token.clone())
        {
            entries.remove(&oldest);
        }
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        let token = format!("{:x}-{sequence:x}", unix_millis());
        entries.insert(
            token.clone(),
            MediaEntry {
                remote_url: url,
                expires_at: now + ENTRY_TTL_SECONDS,
            },
        );
        Ok(media_url_for_token(&token))
    }

    pub fn target(&self, token: &str) -> Option<String> {
        if token.is_empty()
            || token.len() > MAX_TOKEN_CHARS
            || !token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return None;
        }
        let now = unix_seconds();
        let mut entries = self.entries.lock().ok()?;
        entries.retain(|_, entry| entry.expires_at > now);
        entries.get(token).map(|entry| entry.remote_url.clone())
    }
}

pub fn handle_protocol(
    context: UriSchemeContext<'_, Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    if context.webview_label() != "main" {
        responder.respond(error_response(StatusCode::FORBIDDEN, "不允许访问媒体代理"));
        return;
    }
    if request.method() != Method::GET && request.method() != Method::HEAD {
        responder.respond(error_response(
            StatusCode::METHOD_NOT_ALLOWED,
            "媒体代理仅支持 GET 和 HEAD",
        ));
        return;
    }
    let token = request.uri().path().trim_matches('/');
    if token.is_empty() || token.contains('/') {
        responder.respond(error_response(StatusCode::NOT_FOUND, "播放地址不存在"));
        return;
    }
    let Some(remote_url) = context
        .app_handle()
        .state::<PlaybackRuntime>()
        .media_target(token)
    else {
        responder.respond(error_response(
            StatusCode::NOT_FOUND,
            "播放地址不存在或已过期",
        ));
        return;
    };
    let range = request
        .headers()
        .get(RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if range
        .as_ref()
        .is_some_and(|value| value.len() > 256 || value.contains(','))
    {
        responder.respond(error_response(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "仅支持单段媒体范围请求",
        ));
        return;
    }
    let head = request.method() == Method::HEAD;
    tauri::async_runtime::spawn(async move {
        let response = match fetch_media(&remote_url, range.as_deref(), head).await {
            Ok(response) => response,
            Err((status, message)) => error_response(status, &message),
        };
        responder.respond(response);
    });
}

async fn fetch_media(
    remote_url: &str,
    range: Option<&str>,
    head: bool,
) -> Result<Response<Vec<u8>>, (StatusCode, String)> {
    let remote_url = validate_remote_url(remote_url)
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
    let client = Client::builder()
        .user_agent("StrMusic/0.1")
        .timeout(REQUEST_TIMEOUT)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS
                || validate_remote_url(attempt.url().as_str()).is_err()
            {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| {
            (
                StatusCode::BAD_GATEWAY,
                format!("无法创建媒体请求：{}", error.without_url()),
            )
        })?;
    let method = if head { Method::HEAD } else { Method::GET };
    let mut request = client.request(method, remote_url);
    request = match range {
        Some(range) => request.header(RANGE, range),
        None => request.header(RANGE, "bytes=0-"),
    };
    let mut response = request.send().await.map_err(|error| {
        (
            StatusCode::BAD_GATEWAY,
            format!("媒体请求失败：{}", error.without_url()),
        )
    })?;
    let status = StatusCode::from_u16(response.status().as_u16()).map_err(|_| {
        (
            StatusCode::BAD_GATEWAY,
            "媒体服务返回了无效状态码".to_owned(),
        )
    })?;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_MEDIA_BYTES)
    {
        return Err((
            StatusCode::BAD_GATEWAY,
            "音频文件超过 128 MB 限制".to_owned(),
        ));
    }
    let has_content_length = response.headers().contains_key(CONTENT_LENGTH);
    let headers = [
        CONTENT_TYPE,
        CONTENT_RANGE,
        CONTENT_LENGTH,
        ACCEPT_RANGES,
        CACHE_CONTROL,
        ETAG,
        LAST_MODIFIED,
    ]
    .into_iter()
    .filter_map(|name| {
        response
            .headers()
            .get(&name)
            .and_then(|value| value.to_str().ok())
            .map(|value| (name, value.to_owned()))
    })
    .collect::<Vec<_>>();
    let bytes = if head {
        Vec::new()
    } else {
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| {
            (
                StatusCode::BAD_GATEWAY,
                format!("读取音频数据失败：{}", error.without_url()),
            )
        })? {
            if chunk.len() as u64 > MAX_MEDIA_BYTES.saturating_sub(bytes.len() as u64) {
                return Err((
                    StatusCode::BAD_GATEWAY,
                    "音频文件超过 128 MB 限制".to_owned(),
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
        bytes
    };
    let mut builder = Response::builder()
        .status(status)
        .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    for (name, value) in headers {
        builder = builder.header(name, value);
    }
    if !head && !has_content_length {
        builder = builder.header(CONTENT_LENGTH, bytes.len());
    }
    builder.body(bytes).map_err(|error| {
        (
            StatusCode::BAD_GATEWAY,
            format!("无法构建媒体响应：{error}"),
        )
    })
}

fn error_response(status: StatusCode, message: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(ALLOW, "GET, HEAD")
        .body(message.as_bytes().to_vec())
        .unwrap_or_else(|_| {
            let mut response = Response::new(message.as_bytes().to_vec());
            *response.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
            response
        })
}

fn media_url_for_token(token: &str) -> String {
    #[cfg(any(windows, target_os = "android"))]
    {
        format!("http://{MEDIA_PROTOCOL}.localhost/{token}")
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        format!("{MEDIA_PROTOCOL}://localhost/{token}")
    }
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_and_expires_tokens() {
        let registry = MediaRegistry::default();
        let media_url = registry
            .register("https://example.com/song.mp3")
            .expect("register media URL");
        let token = media_url.rsplit('/').next().expect("token");
        assert_eq!(
            registry.target(token).as_deref(),
            Some("https://example.com/song.mp3")
        );
        assert!(registry.target("missing").is_none());
        assert!(registry.register("http://127.0.0.1/song.mp3").is_err());
    }
}
