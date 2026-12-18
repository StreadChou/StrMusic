use super::stream::{MAX_MEDIA_BYTES, content_range};
use crate::storage::validate_remote_url;
use reqwest::{
    Client, StatusCode,
    header::{CONTENT_RANGE, CONTENT_TYPE, RANGE},
    redirect::Policy,
};
use std::time::Duration;

const PROBE_TIMEOUT: Duration = Duration::from_secs(8);
const PROBE_BYTES: usize = 64 * 1024;
const MAX_REDIRECTS: usize = 5;

pub(super) async fn ensure_playable_media_url(value: &str) -> Result<(), String> {
    let url = validate_remote_url(value).map_err(|error| error.to_string())?;
    let client = Client::builder()
        .user_agent("StrMusic/0.1")
        .timeout(PROBE_TIMEOUT)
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
        .map_err(|error| format!("无法创建音频探测请求：{}", error.without_url()))?;
    let mut response = client
        .get(url)
        .header(RANGE, format!("bytes=0-{}", PROBE_BYTES - 1))
        .send()
        .await
        .map_err(|error| format!("音频地址无法访问：{}", error.without_url()))?;
    let status = response.status();
    if !matches!(status, StatusCode::OK | StatusCode::PARTIAL_CONTENT) {
        return Err(format!("音频地址不可用（HTTP {}）", status.as_u16()));
    }
    let size = if status == StatusCode::PARTIAL_CONTENT {
        let (first, _, total) = response
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .and_then(content_range)
            .ok_or("无效的音频范围响应")?;
        if first != 0 {
            return Err("音频探测位置错误".into());
        }
        Some(total)
    } else {
        response.content_length()
    };
    if size.is_some_and(|length| length > MAX_MEDIA_BYTES) {
        return Err("音频文件超过 128 MB 限制".to_owned());
    }
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut bytes = Vec::with_capacity(PROBE_BYTES);
    while bytes.len() < PROBE_BYTES {
        let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("读取音频探测数据失败：{}", error.without_url()))?
        else {
            break;
        };
        let remaining = PROBE_BYTES.saturating_sub(bytes.len());
        bytes.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        if chunk.len() >= remaining {
            break;
        }
    }
    if bytes.is_empty() {
        return Err("音频地址返回了空内容".to_owned());
    }
    if !is_playable_response(content_type.as_deref(), &bytes) {
        return Err("音频地址返回的内容不是可播放的媒体文件".to_owned());
    }
    Ok(())
}

pub(super) fn is_playable_response(content_type: Option<&str>, bytes: &[u8]) -> bool {
    let content_type = content_type
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if content_type.starts_with("text/")
        || content_type.ends_with("json")
        || content_type.ends_with("xml")
    {
        return false;
    }
    if content_type.starts_with("audio/")
        || content_type.starts_with("video/")
        || matches!(
            content_type.as_str(),
            "application/ogg"
                | "application/x-ogg"
                | "application/mpeg"
                | "application/mp4"
                | "application/x-mpeg"
                | "application/x-flac"
                | "application/x-m4a"
                | "application/vnd.apple.mpegurl"
                | "application/x-mpegurl"
        )
    {
        return true;
    }
    looks_like_audio(bytes)
}

fn looks_like_audio(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && (bytes.starts_with(b"ID3")
            || bytes.starts_with(b"fLaC")
            || bytes.starts_with(b"OggS")
            || bytes.starts_with(b"MAC ")
            || bytes.starts_with(b"\x1a\x45\xdf\xa3")
            || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"))
            || (bytes.starts_with(b"FORM") && bytes.get(8..12) == Some(b"AIFF"))
            || bytes.get(4..8) == Some(b"ftyp")
            || (bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_audio_content_types_and_known_file_headers() {
        assert!(is_playable_response(Some("audio/mpeg"), b"ID3"));
        assert!(is_playable_response(
            Some("application/octet-stream"),
            b"fLaC\x00\x00"
        ));
        assert!(is_playable_response(None, b"OggS\x00\x00"));
        assert!(is_playable_response(
            Some("application/octet-stream"),
            b"\x00\x00\x00\x20ftypM4A "
        ));
    }

    #[test]
    fn rejects_html_json_and_unknown_payloads() {
        assert!(!is_playable_response(Some("text/html"), b"<html>"));
        assert!(!is_playable_response(
            Some("application/json"),
            br#"{"error":"expired"}"#
        ));
        assert!(!is_playable_response(
            Some("application/octet-stream"),
            b"not audio"
        ));
    }
}
