use super::{
    runtime::PlaybackRuntime,
    stream::{MediaStream, RequestedRange},
};
use crate::storage::validate_remote_url;
use reqwest::{
    Method,
    header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE},
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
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
const ENTRY_TTL_SECONDS: u64 = 4 * 60 * 60;
const RESPONSE_BYTES: usize = 192 * 1024;

struct MediaEntry {
    remote_url: String,
    expires_at: u64,
}

#[derive(Default)]
pub struct MediaRegistry {
    entries: Mutex<HashMap<String, MediaEntry>>,
    sequence: AtomicU64,
    active: Mutex<Option<(String, Arc<MediaStream>)>>,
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

    pub fn close_stream(&self, token: Option<&str>) {
        if let Ok(mut active) = self.active.lock()
            && token.is_none_or(|expected| active.as_ref().is_some_and(|(id, _)| id == expected))
            && let Some((_, stream)) = active.take()
        {
            stream.close();
        }
    }

    pub fn stream(&self, token: &str) -> Option<Arc<MediaStream>> {
        let url = self.target(token)?;
        let mut active = self.active.lock().ok()?;
        if let Some((current, stream)) = active.as_ref()
            && current == token
            && !stream.is_closed()
        {
            return Some(stream.clone());
        }
        let stream = Arc::new(MediaStream::new(&url).ok()?);
        if let Some((_, previous)) = active.replace((token.to_string(), stream.clone())) {
            previous.close();
        }
        Some(stream)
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
    let range = match request.headers().get(RANGE) {
        Some(header) => header.to_str().ok().and_then(RequestedRange::parse),
        None => Some(RequestedRange::default()),
    };
    let Some(range) = range else {
        responder.respond(error_response(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "仅支持单段媒体范围请求",
        ));
        return;
    };
    let Some(stream) = context
        .app_handle()
        .state::<PlaybackRuntime>()
        .media_stream(token)
    else {
        responder.respond(error_response(
            StatusCode::NOT_FOUND,
            "播放地址不存在或已过期",
        ));
        return;
    };
    let head = request.method() == Method::HEAD;
    tauri::async_runtime::spawn(async move {
        let response = fetch_media(&stream, range, head)
            .await
            .unwrap_or_else(|error| error_response(StatusCode::BAD_GATEWAY, &error));
        responder.respond(response);
    });
}

// A WebView protocol response is buffered in full. Return a bounded 206 even for
// open-ended ranges, as Tauri's built-in asset protocol does for local files.
async fn fetch_media(
    stream: &MediaStream,
    range: RequestedRange,
    head: bool,
) -> Result<Response<Vec<u8>>, String> {
    let part = stream
        .read(range, if head { 1 } else { RESPONSE_BYTES })
        .await?;
    let mut builder = Response::builder()
        .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            "Access-Control-Expose-Headers",
            "Content-Range, Accept-Ranges, Content-Length",
        )
        .header(ACCEPT_RANGES, if part.seekable { "bytes" } else { "none" })
        .header(CONTENT_TYPE, part.mime);
    let total = part
        .size
        .map_or_else(|| "*".to_owned(), |size| size.to_string());
    if head {
        if let Some(size) = part.size {
            builder = builder.header(CONTENT_LENGTH, size);
        }
        return builder.body(Vec::new()).map_err(|e| e.to_string());
    }
    if part.bytes.is_empty() {
        return builder
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(CONTENT_RANGE, format!("bytes */{total}"))
            .body(Vec::new())
            .map_err(|e| e.to_string());
    }
    let end = part.offset + part.bytes.len() as u64 - 1;
    builder
        .status(StatusCode::PARTIAL_CONTENT)
        .header(
            CONTENT_RANGE,
            format!("bytes {}-{end}/{total}", part.offset),
        )
        .header(CONTENT_LENGTH, part.bytes.len())
        .body(part.bytes)
        .map_err(|e| e.to_string())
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
