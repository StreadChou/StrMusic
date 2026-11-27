use crate::MusicSourceAdapter::models::{PlaybackMeta, SourceId};
use crate::playback_quality::{
    ALLOWED_QUALITIES, DEFAULT_PLAYBACK_QUALITY, normalize_quality_priority,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MAX_IDENTIFIER_CHARS: usize = 200;
const MAX_TITLE_CHARS: usize = 500;
const MAX_ALBUM_CHARS: usize = 500;
const MAX_ARTIST_CHARS: usize = 500;
const MAX_QUALITY_CHARS: usize = 20;
const MAX_DURATION_SECONDS: u32 = 24 * 60 * 60;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolveMusicUrlRequest {
    pub source: String,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub qualities: Option<Vec<String>>,
    pub track: PlaybackTrack,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackTrack {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_seconds: u32,
    #[serde(default)]
    pub playback: Option<PlaybackMeta>,
}

#[derive(Debug, Clone)]
pub struct ValidatedPlaybackRequest {
    pub source: SourceId,
    pub qualities: Vec<String>,
    pub track: PlaybackTrack,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedMusicUrl {
    pub media_url: String,
    pub source_id: i64,
    pub source_name: String,
    pub quality: String,
    pub session_id: String,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct RuntimeSourceCapability {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub qualitys: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeScriptInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub homepage: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRuntimeBootstrap {
    pub source: RuntimeScriptInfo,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRuntimeInitRequest {
    pub status: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub sources: Option<BTreeMap<String, RuntimeSourceCapability>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRuntimeFailureRequest {
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRuntimeResponseRequest {
    pub request_id: String,
    pub status: bool,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

pub fn validate_request(
    request: ResolveMusicUrlRequest,
) -> Result<ValidatedPlaybackRequest, String> {
    let source = SourceId::parse(request.source.as_str())
        .ok_or_else(|| format!("不支持的音乐平台：{}", request.source))?;
    let qualities = match request.qualities {
        Some(qualities) if !qualities.is_empty() => {
            normalize_quality_priority(qualities).map_err(|error| error.to_string())?
        }
        _ => vec![validate_quality(
            request
                .quality
                .as_deref()
                .unwrap_or(DEFAULT_PLAYBACK_QUALITY),
        )?],
    };
    let mut track = request.track;
    track.id = validate_identifier(&track.id, "歌曲编号")?;
    track.title = validate_text(&track.title, "歌曲标题", MAX_TITLE_CHARS, false)?;
    track.artist = validate_text(&track.artist, "歌手", MAX_ARTIST_CHARS, true)?;
    track.album = validate_text(&track.album, "专辑", MAX_ALBUM_CHARS, true)?;
    if track.duration_seconds > MAX_DURATION_SECONDS {
        return Err("歌曲时长超出允许范围".to_owned());
    }
    if let Some(playback) = track.playback.as_mut() {
        playback.hash = validate_optional_identifier(playback.hash.take(), "音频 hash")?;
        playback.album_audio_id =
            validate_optional_identifier(playback.album_audio_id.take(), "专辑音频编号")?;
        playback.song_id = validate_optional_identifier(playback.song_id.take(), "歌曲 ID")?;
        playback.copyright_id =
            validate_optional_identifier(playback.copyright_id.take(), "版权编号")?;
        playback.str_media_mid =
            validate_optional_identifier(playback.str_media_mid.take(), "媒体 MID")?;
        playback.album_mid = validate_optional_identifier(playback.album_mid.take(), "专辑 MID")?;
    }
    track.playback = track.playback.and_then(PlaybackMeta::into_option);
    if source == SourceId::Kugou
        && track
            .playback
            .as_ref()
            .and_then(|playback| playback.hash.as_ref())
            .is_none()
    {
        return Err("当前曲目缺少播放 hash，请刷新曲目后重试".to_owned());
    }
    Ok(ValidatedPlaybackRequest {
        source,
        qualities,
        track,
    })
}

pub fn quality_candidates(priorities: &[String], supported: &[String]) -> Vec<String> {
    priorities
        .iter()
        .filter(|quality| {
            ALLOWED_QUALITIES.contains(&quality.as_str())
                && supported.iter().any(|item| item == *quality)
        })
        .cloned()
        .collect()
}

pub fn lx_music_info(source: SourceId, track: &PlaybackTrack) -> Value {
    let playback = track.playback.clone().unwrap_or_default();
    let songmid = match source {
        SourceId::Migu => playback.song_id.clone().unwrap_or_else(|| track.id.clone()),
        SourceId::Kugou => track.id.clone(),
        _ => track.id.clone(),
    };
    let mut info = json!({
        "id": track.id,
        "name": track.title,
        "singer": track.artist,
        "artist": track.artist,
        "source": source.as_id(),
        "songmid": songmid,
        "interval": format_interval(track.duration_seconds),
        "albumName": track.album,
        "img": "",
        "typeUrl": {},
        "albumId": "",
        "types": ALLOWED_QUALITIES
            .iter()
            .map(|quality| json!({ "type": quality, "size": null }))
            .collect::<Vec<_>>(),
        "_types": ALLOWED_QUALITIES
            .iter()
            .map(|quality| ((*quality).to_owned(), json!({})))
            .collect::<serde_json::Map<_, _>>(),
    });
    if let Some(object) = info.as_object_mut() {
        match source {
            SourceId::Kugou => {
                if let Some(hash) = playback.hash {
                    object.insert("hash".to_owned(), Value::String(hash));
                }
                if let Some(album_audio_id) = playback.album_audio_id {
                    object.insert("albumAudioId".to_owned(), Value::String(album_audio_id));
                }
            }
            SourceId::Qq => {
                if let Some(song_id) = playback.song_id {
                    object.insert("songId".to_owned(), Value::String(song_id));
                }
                if let Some(str_media_mid) = playback.str_media_mid {
                    object.insert("strMediaMid".to_owned(), Value::String(str_media_mid));
                }
                if let Some(album_mid) = playback.album_mid {
                    object.insert("albumMid".to_owned(), Value::String(album_mid));
                }
            }
            SourceId::Migu => {
                if let Some(copyright_id) = playback.copyright_id {
                    object.insert("copyrightId".to_owned(), Value::String(copyright_id));
                }
                if let Some(song_id) = playback.song_id {
                    object.insert("songId".to_owned(), Value::String(song_id));
                }
            }
            SourceId::Kuwo | SourceId::Netease => {}
        }
    }
    info
}

fn validate_text(
    value: &str,
    field: &str,
    max_chars: usize,
    allow_empty: bool,
) -> Result<String, String> {
    let value = value.trim();
    if !allow_empty && value.is_empty() {
        return Err(format!("{field}不能为空"));
    }
    if value.chars().count() > max_chars {
        return Err(format!("{field}不能超过 {max_chars} 个字符"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{field}包含无效字符"));
    }
    Ok(value.to_owned())
}

fn validate_quality(value: &str) -> Result<String, String> {
    let quality = value.trim().to_ascii_lowercase();
    if quality.is_empty()
        || quality.chars().count() > MAX_QUALITY_CHARS
        || !ALLOWED_QUALITIES.contains(&quality.as_str())
    {
        return Err(format!("不支持的播放音质：{}", value.trim()));
    }
    Ok(quality)
}

fn validate_identifier(value: &str, field: &str) -> Result<String, String> {
    let value = validate_text(value, field, MAX_IDENTIFIER_CHARS, false)?;
    if value.chars().any(char::is_whitespace) {
        return Err(format!("{field}格式无效"));
    }
    Ok(value)
}

fn validate_optional_identifier(
    value: Option<String>,
    field: &str,
) -> Result<Option<String>, String> {
    match value {
        Some(value) if !value.trim().is_empty() => validate_identifier(&value, field).map(Some),
        _ => Ok(None),
    }
}

fn format_interval(seconds: u32) -> String {
    if seconds == 0 {
        return String::new();
    }
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(source: &str, playback: Option<PlaybackMeta>) -> ResolveMusicUrlRequest {
        ResolveMusicUrlRequest {
            source: source.to_owned(),
            quality: None,
            qualities: None,
            track: PlaybackTrack {
                id: "123".to_owned(),
                title: "Test".to_owned(),
                artist: "Artist".to_owned(),
                album: "Album".to_owned(),
                duration_seconds: 180,
                playback,
            },
        }
    }

    #[test]
    fn validates_and_builds_lx_music_info() {
        let request = validate_request(request(
            "kg",
            Some(PlaybackMeta {
                hash: Some("ABCDEF".to_owned()),
                album_audio_id: Some("99".to_owned()),
                ..PlaybackMeta::default()
            }),
        ))
        .expect("valid request");
        let info = lx_music_info(request.source, &request.track);
        assert_eq!(info["songmid"], "123");
        assert_eq!(info["id"], "123");
        assert_eq!(info["hash"], "ABCDEF");
        assert_eq!(info["albumAudioId"], "99");
        assert_eq!(info["interval"], "03:00");
    }

    #[test]
    fn rejects_kugou_tracks_without_hash() {
        let error = validate_request(request("kg", None)).expect_err("missing hash");
        assert!(error.contains("hash"));
    }

    #[test]
    fn orders_supported_quality_candidates() {
        assert_eq!(
            quality_candidates(
                &["flac24bit".to_owned(), "320k".to_owned(), "128k".to_owned()],
                &["128k".to_owned(), "320k".to_owned()]
            ),
            vec!["320k".to_owned(), "128k".to_owned()]
        );
        assert_eq!(
            quality_candidates(
                &["flac".to_owned(), "flac24bit".to_owned(), "128k".to_owned()],
                &["128k".to_owned(), "flac".to_owned()]
            ),
            vec!["flac".to_owned(), "128k".to_owned()]
        );
    }
}
