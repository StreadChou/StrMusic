use super::{
    base::{value_string, value_u32},
    models::{PlaybackMeta, SourceId},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{
    Client,
    header::{REFERER, USER_AGENT},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{sync::OnceLock, time::Duration};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_ID_CHARS: usize = 200;
const MAX_TITLE_CHARS: usize = 500;
const MAX_ARTIST_CHARS: usize = 500;
const MAX_LYRIC_LINES: usize = 2000;
const MAX_LINE_CHARS: usize = 500;
const MAX_DURATION_SECONDS: u32 = 24 * 60 * 60;
const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Mobile Safari/537.36";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsRequest {
    pub source: String,
    pub track: LyricsTrack,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTrack {
    pub id: String,
    #[serde(default)]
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

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackLyrics {
    pub source: String,
    pub source_name: String,
    pub lines: Vec<LyricLine>,
}

struct ValidatedLyricsRequest {
    source: SourceId,
    track: LyricsTrack,
}

pub async fn load(request: LyricsRequest) -> Result<TrackLyrics, String> {
    let request = validate_request(request)?;
    let lines = match request.source {
        SourceId::Kuwo => load_kuwo(&request.track).await?,
        SourceId::Kugou => load_kugou(&request.track).await?,
        SourceId::Qq => load_qq(&request.track).await?,
        SourceId::Netease => load_netease(&request.track).await?,
        SourceId::Migu => load_migu(&request.track).await?,
    };
    if lines.is_empty() {
        return Err("这首歌暂时没有可用的同步歌词".to_owned());
    }
    Ok(TrackLyrics {
        source: request.source.as_id().to_owned(),
        source_name: source_name(request.source).to_owned(),
        lines,
    })
}

fn validate_request(request: LyricsRequest) -> Result<ValidatedLyricsRequest, String> {
    let source = SourceId::parse(request.source.trim())
        .ok_or_else(|| format!("不支持的音乐平台：{}", request.source))?;
    let mut track = request.track;
    track.id = validate_id(&track.id, "歌曲编号")?;
    track.title = validate_text(&track.title, "歌曲标题", MAX_TITLE_CHARS, false)?;
    track.artist = validate_text(&track.artist, "歌手", MAX_ARTIST_CHARS, true)?;
    track.album = validate_text(&track.album, "专辑", MAX_TITLE_CHARS, true)?;
    if track.duration_seconds > MAX_DURATION_SECONDS {
        return Err("歌曲时长超出允许范围".to_owned());
    }
    if let Some(playback) = track.playback.as_mut() {
        playback.hash = validate_optional_id(playback.hash.take(), "音频 hash")?;
        playback.album_audio_id =
            validate_optional_id(playback.album_audio_id.take(), "专辑音频编号")?;
        playback.song_id = validate_optional_id(playback.song_id.take(), "歌曲 ID")?;
        playback.copyright_id = validate_optional_id(playback.copyright_id.take(), "版权编号")?;
        playback.str_media_mid = validate_optional_id(playback.str_media_mid.take(), "媒体 MID")?;
        playback.album_mid = validate_optional_id(playback.album_mid.take(), "专辑 MID")?;
    }
    track.playback = track.playback.and_then(PlaybackMeta::into_option);
    if source == SourceId::Kugou
        && track
            .playback
            .as_ref()
            .and_then(|playback| playback.hash.as_ref())
            .is_none()
    {
        return Err("酷狗曲目缺少歌词 hash，请刷新曲目后重试".to_owned());
    }
    Ok(ValidatedLyricsRequest { source, track })
}

fn validate_id(value: &str, label: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > MAX_ID_CHARS
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
    {
        return Err(format!("{label}格式不正确"));
    }
    Ok(value.to_owned())
}

fn validate_optional_id(value: Option<String>, label: &str) -> Result<Option<String>, String> {
    value.map(|value| validate_id(&value, label)).transpose()
}

fn validate_text(
    value: &str,
    label: &str,
    max_chars: usize,
    allow_empty: bool,
) -> Result<String, String> {
    let value = value.trim();
    if (!allow_empty && value.is_empty()) || value.chars().count() > max_chars {
        return Err(format!("{label}格式不正确"));
    }
    Ok(value.to_owned())
}

fn source_name(source: SourceId) -> &'static str {
    match source {
        SourceId::Kuwo => "酷我音乐",
        SourceId::Kugou => "酷狗音乐",
        SourceId::Qq => "QQ 音乐",
        SourceId::Netease => "网易云音乐",
        SourceId::Migu => "咪咕音乐",
    }
}

async fn load_kuwo(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let body = get_json(
        "https://m.kuwo.cn/newh5/singles/songinfoandlrc",
        &[("musicId", track.id.as_str()), ("httpsStatus", "1")],
        Some("https://m.kuwo.cn/"),
        Some(MOBILE_USER_AGENT),
    )
    .await?;
    let rows = body["data"]["lrclist"]
        .as_array()
        .ok_or_else(|| "酷我音乐没有返回歌词".to_owned())?;
    let mut lines = rows
        .iter()
        .filter_map(|row| {
            let text = value_string(row, &["lineLyric"]);
            let seconds = value_string(row, &["time"]).parse::<f64>().ok()?;
            if text.is_empty() || !seconds.is_finite() || seconds < 0.0 {
                return None;
            }
            Some(LyricLine {
                time_ms: (seconds * 1000.0).round() as u64,
                text: clean_text(&text),
            })
        })
        .filter(|line| !line.text.is_empty())
        .collect::<Vec<_>>();
    Ok(finish_lines(&mut lines))
}

async fn load_kugou(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let hash = track
        .playback
        .as_ref()
        .and_then(|playback| playback.hash.as_deref())
        .ok_or_else(|| "酷狗曲目缺少歌词 hash，请刷新曲目后重试".to_owned())?;
    let duration = track.duration_seconds.to_string();
    let body = get_json(
        "https://krcs.kugou.com/search",
        &[
            ("ver", "1"),
            ("man", "yes"),
            ("client", "pc"),
            ("keyword", track.title.as_str()),
            ("hash", hash),
            ("duration", duration.as_str()),
            ("lrctxt", "1"),
        ],
        None,
        Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"),
    )
    .await?;
    let candidate = body["candidates"]
        .as_array()
        .and_then(|candidates| candidates.first())
        .ok_or_else(|| "酷狗音乐没有找到匹配歌词".to_owned())?;
    let id = value_string(candidate, &["id"]);
    let access_key = value_string(candidate, &["accesskey"]);
    if id.is_empty() || access_key.is_empty() {
        return Err("酷狗音乐没有找到匹配歌词".to_owned());
    }
    let download = get_json(
        "https://lyrics.kugou.com/download",
        &[
            ("ver", "1"),
            ("client", "pc"),
            ("id", id.as_str()),
            ("accesskey", access_key.as_str()),
            ("fmt", "lrc"),
            ("charset", "utf8"),
        ],
        None,
        Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"),
    )
    .await?;
    if value_string(&download, &["fmt"]) != "lrc" {
        return Err("酷狗音乐返回了暂不支持的歌词格式".to_owned());
    }
    let content = value_string(&download, &["content"]);
    let bytes = STANDARD
        .decode(content)
        .map_err(|_| "酷狗音乐歌词内容无法解码".to_owned())?;
    let lyric =
        String::from_utf8(bytes).map_err(|_| "酷狗音乐歌词不是有效的 UTF-8 文本".to_owned())?;
    Ok(parse_lrc(&lyric))
}

async fn load_qq(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let body = get_json(
        "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg",
        &[
            ("songmid", track.id.as_str()),
            ("format", "json"),
            ("nobase64", "1"),
        ],
        Some("https://y.qq.com/"),
        Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"),
    )
    .await?;
    if value_u32(&body["code"]) != 0 {
        return Err("QQ 音乐没有返回这首歌的歌词".to_owned());
    }
    Ok(parse_lrc(&value_string(&body, &["lyric"])))
}

async fn load_netease(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let body = get_json(
        "https://music.163.com/api/song/lyric",
        &[
            ("id", track.id.as_str()),
            ("lv", "-1"),
            ("kv", "-1"),
            ("tv", "-1"),
        ],
        Some("https://music.163.com/"),
        Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36"),
    )
    .await?;
    if value_u32(&body["code"]) != 200 {
        return Err("网易云音乐没有返回这首歌的歌词".to_owned());
    }
    Ok(parse_lrc(&value_string(&body["lrc"], &["lyric"])))
}

async fn load_migu(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let song_id = track
        .playback
        .as_ref()
        .and_then(|playback| playback.song_id.as_deref())
        .unwrap_or(track.id.as_str());
    let client = client()?;
    let response = client
        .post("https://c.musicapp.migu.cn/MIGUM2.0/v1.0/content/resourceinfo.do")
        .query(&[("resourceType", "2")])
        .form(&[("resourceId", song_id)])
        .header(USER_AGENT, MOBILE_USER_AGENT)
        .header(REFERER, "https://app.c.nf.migu.cn/")
        .send()
        .await
        .map_err(network_error)?;
    let body: Value = serde_json::from_slice(&read_limited(response).await?)
        .map_err(|_| "咪咕音乐返回的歌词信息无法解析".to_owned())?;
    let resource = body["resource"]
        .as_array()
        .and_then(|resources| resources.first())
        .ok_or_else(|| "咪咕音乐没有返回这首歌的歌词".to_owned())?;
    let lyric_url = value_string(resource, &["lrcUrl"]);
    let lyric_url =
        reqwest::Url::parse(&lyric_url).map_err(|_| "咪咕音乐返回了无效的歌词地址".to_owned())?;
    if lyric_url.scheme() != "https"
        || lyric_url.host_str() != Some("d.musicapp.migu.cn")
        || !lyric_url.username().is_empty()
        || lyric_url.password().is_some()
    {
        return Err("咪咕音乐返回了不受信任的歌词地址".to_owned());
    }
    if lyric_url.as_str().is_empty() {
        return Err("咪咕音乐没有可用的 LRC 歌词".to_owned());
    }
    let lyric = get_text(
        lyric_url.as_str(),
        None,
        Some("https://app.c.nf.migu.cn/"),
        Some(MOBILE_USER_AGENT),
    )
    .await?;
    Ok(parse_lrc(&lyric))
}

async fn get_json(
    url: &str,
    query: &[(&str, &str)],
    referer: Option<&str>,
    user_agent: Option<&str>,
) -> Result<Value, String> {
    let text = get_text(url, Some(query), referer, user_agent).await?;
    serde_json::from_str(&text).map_err(|_| "音乐平台返回的歌词数据无法解析".to_owned())
}

async fn get_text(
    url: &str,
    query: Option<&[(&str, &str)]>,
    referer: Option<&str>,
    user_agent: Option<&str>,
) -> Result<String, String> {
    let client = client()?;
    let mut request = client.get(url);
    if let Some(query) = query {
        request = request.query(query);
    }
    if let Some(referer) = referer {
        request = request.header(REFERER, referer);
    }
    if let Some(user_agent) = user_agent {
        request = request.header(USER_AGENT, user_agent);
    }
    let response = request.send().await.map_err(network_error)?;
    let bytes = read_limited(response).await?;
    String::from_utf8(bytes).map_err(|_| "音乐平台返回的歌词不是有效的文本".to_owned())
}

fn client() -> Result<&'static Client, String> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .user_agent("StrMusic/0.1")
                .timeout(Duration::from_secs(10))
                .build()
                .ok()
        })
        .as_ref()
        .ok_or_else(|| "无法初始化歌词网络客户端".to_owned())
}

async fn read_limited(response: reqwest::Response) -> Result<Vec<u8>, String> {
    if !response.status().is_success() {
        return Err(format!(
            "音乐平台歌词请求失败（HTTP {}）",
            response.status()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err("音乐平台返回的歌词内容超出允许大小".to_owned());
    }
    let bytes = response.bytes().await.map_err(network_error)?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err("音乐平台返回的歌词内容超出允许大小".to_owned());
    }
    Ok(bytes.to_vec())
}

fn network_error(error: reqwest::Error) -> String {
    format!("歌词请求失败：{}", error.without_url())
}

fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let raw = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let offset_ms = parse_offset(&raw);
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let raw_line = raw_line.trim();
        if raw_line.is_empty() {
            continue;
        }
        let (times, text) = split_time_tags(raw_line);
        if times.is_empty() {
            continue;
        }
        let text = clean_text(text);
        if text.is_empty() {
            continue;
        }
        for time_ms in times {
            let adjusted = if offset_ms >= 0 {
                time_ms.saturating_add(offset_ms as u64)
            } else {
                time_ms.saturating_sub(offset_ms.unsigned_abs())
            };
            lines.push(LyricLine {
                time_ms: adjusted,
                text: text.clone(),
            });
        }
    }
    finish_lines(&mut lines)
}

fn parse_offset(raw: &str) -> i64 {
    raw.lines()
        .find_map(|line| {
            let line = line.trim();
            let value = line
                .strip_prefix("[offset:")
                .or_else(|| line.strip_prefix("[OFFSET:"))?
                .strip_suffix(']')?
                .trim();
            value.parse::<i64>().ok()
        })
        .unwrap_or(0)
        .clamp(-60_000, 60_000)
}

fn split_time_tags(line: &str) -> (Vec<u64>, &str) {
    let mut rest = line;
    let mut times = Vec::new();
    loop {
        rest = rest.trim_start();
        if !rest.starts_with('[') {
            break;
        }
        let Some(end) = rest.find(']') else {
            break;
        };
        let label = rest[1..end].trim();
        let Some(time_ms) = parse_timestamp(label) else {
            break;
        };
        times.push(time_ms);
        rest = &rest[end + 1..];
    }
    (times, rest)
}

fn parse_timestamp(label: &str) -> Option<u64> {
    let parts = label.split(':').collect::<Vec<_>>();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let mut seconds_part = parts.last()?.trim();
    let mut milliseconds = 0_u64;
    if let Some((seconds, fraction)) = seconds_part.split_once('.') {
        seconds_part = seconds.trim();
        milliseconds = parse_fraction(fraction)?;
    }
    let whole_seconds = seconds_part.parse::<u64>().ok()?;
    if whole_seconds >= 60 {
        return None;
    }
    let mut total_seconds = whole_seconds;
    if parts.len() == 3 {
        let hours = parts[0].trim().parse::<u64>().ok()?;
        let minutes = parts[1].trim().parse::<u64>().ok()?;
        if minutes >= 60 {
            return None;
        }
        total_seconds = total_seconds
            .saturating_add(minutes.saturating_mul(60))
            .saturating_add(hours.saturating_mul(3600));
    } else {
        total_seconds =
            total_seconds.saturating_add(parts[0].trim().parse::<u64>().ok()?.saturating_mul(60));
    }
    Some(
        total_seconds
            .saturating_mul(1000)
            .saturating_add(milliseconds),
    )
}

fn parse_fraction(fraction: &str) -> Option<u64> {
    if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let mut digits = fraction.chars().take(3).collect::<String>();
    while digits.len() < 3 {
        digits.push('0');
    }
    digits.parse().ok()
}

fn clean_text(value: &str) -> String {
    value
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#039;", "'")
        .chars()
        .filter(|character| !character.is_control() || *character == '\t')
        .take(MAX_LINE_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn finish_lines(lines: &mut Vec<LyricLine>) -> Vec<LyricLine> {
    lines.retain(|line| !line.text.is_empty());
    lines.sort_by_key(|line| line.time_ms);
    if lines.len() > MAX_LYRIC_LINES {
        lines.truncate(MAX_LYRIC_LINES);
    }
    std::mem::take(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_multiple_time_tags() {
        let lines = parse_lrc("[00:01.20]第一句\n[00:03.40][00:05.50]第二句");
        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines[0],
            LyricLine {
                time_ms: 1200,
                text: "第一句".to_owned()
            }
        );
        assert_eq!(lines[1].time_ms, 3400);
        assert_eq!(lines[2].time_ms, 5500);
    }

    #[test]
    fn applies_offset_and_decodes_entities() {
        let lines = parse_lrc("[offset:500]\n[00:01.00]A &amp; B\n[00:02.00]");
        assert_eq!(
            lines,
            vec![LyricLine {
                time_ms: 1500,
                text: "A & B".to_owned()
            }]
        );
    }

    #[test]
    fn rejects_unusable_ids_and_oversized_input() {
        assert!(validate_id("../bad", "歌曲编号").is_err());
        assert!(validate_id("abc_123", "歌曲编号").is_err());
        assert!(validate_text("", "歌曲标题", MAX_TITLE_CHARS, false).is_err());
        assert!(parse_lrc("plain text without timestamps").is_empty());
    }
}
