use super::{
    base::{value_string, value_u32},
    models::{PlaybackMeta, SourceId},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::ZlibDecoder;
use reqwest::{
    Client,
    header::{REFERER, USER_AGENT},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, io::Read, sync::OnceLock, time::Duration};

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_ID_CHARS: usize = 200;
const MAX_TITLE_CHARS: usize = 500;
const MAX_ARTIST_CHARS: usize = 500;
const MAX_LYRIC_LINES: usize = 2000;
const MAX_LINE_CHARS: usize = 500;
const MAX_WORDS_PER_LINE: usize = 500;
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
pub struct LyricWord {
    pub time_ms: u64,
    pub duration_ms: u32,
    pub text: String,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub romanization: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<LyricWord>,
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
        return Err("当前曲目缺少歌词 hash，请刷新曲目后重试".to_owned());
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
    crate::platform_names::default_display_name(source.as_id()).unwrap_or("音乐平台")
}

async fn load_kuwo(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    if let Ok(bytes) = get_bytes(
        "https://mlyric.kuwo.cn/mobi.s",
        &[
            ("f", "web"),
            ("type", "lyric"),
            ("lrcx", "1"),
            ("rid", track.id.as_str()),
            ("encode", "utf8"),
        ],
        Some("https://www.kuwo.cn/"),
        Some(MOBILE_USER_AGENT),
    )
    .await
        && let Ok(decoded) = decode_kuwo_lyric(&bytes)
    {
        let lines = parse_kuwo_rich_lyric(&decoded);
        if !lines.is_empty() {
            return Ok(lines);
        }
    }
    load_kuwo_plain(track).await
}

async fn load_kuwo_plain(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let body = get_json(
        "https://m.kuwo.cn/newh5/singles/songinfoandlrc",
        &[("musicId", track.id.as_str()), ("httpsStatus", "1")],
        Some("https://m.kuwo.cn/"),
        Some(MOBILE_USER_AGENT),
    )
    .await?;
    let rows = body["data"]["lrclist"]
        .as_array()
        .ok_or_else(|| "当前平台没有返回歌词".to_owned())?;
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
                translation: None,
                romanization: None,
                words: Vec::new(),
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
        .ok_or_else(|| "当前曲目缺少歌词 hash，请刷新曲目后重试".to_owned())?;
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
        .ok_or_else(|| "当前平台没有找到匹配歌词".to_owned())?;
    let id = value_string(candidate, &["id"]);
    let access_key = value_string(candidate, &["accesskey"]);
    if id.is_empty() || access_key.is_empty() {
        return Err("当前平台没有找到匹配歌词".to_owned());
    }
    let preferred_format =
        if value_u32(&candidate["krctype"]) == 1 && value_u32(&candidate["contenttype"]) != 1 {
            "krc"
        } else {
            "lrc"
        };
    let mut first_error = None;
    for format in [preferred_format, "lrc"] {
        match load_kugou_format(&id, &access_key, format).await {
            Ok(lines) if !lines.is_empty() => return Ok(lines),
            Ok(_) => {}
            Err(error) => first_error = Some(error),
        }
        if format == "lrc" {
            break;
        }
    }
    Err(first_error.unwrap_or_else(|| "当前平台没有返回可用歌词".to_owned()))
}

async fn load_kugou_format(
    id: &str,
    access_key: &str,
    format: &str,
) -> Result<Vec<LyricLine>, String> {
    let download = get_json(
        "https://lyrics.kugou.com/download",
        &[
            ("ver", "1"),
            ("client", "pc"),
            ("id", id),
            ("accesskey", access_key),
            ("fmt", format),
            ("charset", "utf8"),
        ],
        None,
        Some("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36"),
    )
    .await?;
    let returned_format = value_string(&download, &["fmt"]);
    let content = value_string(&download, &["content"]);
    if returned_format == "krc" {
        return decode_kugou_krc(&content);
    }
    if returned_format != "lrc" {
        return Err("当前平台返回了暂不支持的歌词格式".to_owned());
    }
    let bytes = STANDARD
        .decode(content)
        .map_err(|_| "歌词内容无法解码".to_owned())?;
    let lyric = String::from_utf8(bytes).map_err(|_| "歌词不是有效的 UTF-8 文本".to_owned())?;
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
        return Err("当前平台没有返回这首歌的歌词".to_owned());
    }
    let mut lines = parse_lrc(&value_string(&body, &["lyric"]));
    attach_lyric_extra(
        &mut lines,
        &value_string(&body, &["trans"]),
        LyricExtraKind::Translation,
    );
    Ok(lines)
}

async fn load_netease(track: &LyricsTrack) -> Result<Vec<LyricLine>, String> {
    let body = get_json(
        "https://music.163.com/api/song/lyric",
        &[
            ("id", track.id.as_str()),
            ("lv", "-1"),
            ("kv", "-1"),
            ("tv", "-1"),
            ("rv", "-1"),
            ("yv", "-1"),
            ("ytv", "-1"),
            ("yrv", "-1"),
        ],
        Some("https://music.163.com/"),
        Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36"),
    )
    .await?;
    if value_u32(&body["code"]) != 200 {
        return Err("当前平台没有返回这首歌的歌词".to_owned());
    }
    Ok(parse_netease_lyrics(&body))
}

fn parse_netease_lyrics(body: &Value) -> Vec<LyricLine> {
    let yrc = value_string(&body["yrc"], &["lyric"]);
    let ytlrc = value_string(&body["ytlrc"], &["lyric"]);
    let mut lines = parse_netease_yrc(&yrc);
    let uses_yrc = !lines.is_empty();
    if !uses_yrc {
        lines = parse_lrc(&value_string(&body["lrc"], &["lyric"]));
    }

    let translation = preferred_lyric_extra(uses_yrc, &ytlrc, &body["tlyric"]);
    let romanization = preferred_lyric_extra(
        uses_yrc,
        &value_string(&body["yromalrc"], &["lyric"]),
        &body["romalrc"],
    );
    attach_lyric_extra(&mut lines, &translation, LyricExtraKind::Translation);
    attach_lyric_extra(&mut lines, &romanization, LyricExtraKind::Romanization);
    lines
}

fn preferred_lyric_extra(uses_yrc: bool, yrc_extra: &str, fallback: &Value) -> String {
    if uses_yrc && !yrc_extra.trim().is_empty() {
        yrc_extra.to_owned()
    } else {
        value_string(fallback, &["lyric"])
    }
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
        .map_err(|_| "歌词信息无法解析".to_owned())?;
    let resource = body["resource"]
        .as_array()
        .and_then(|resources| resources.first())
        .ok_or_else(|| "当前平台没有返回这首歌的歌词".to_owned())?;
    let lyric_url = validate_migu_lyric_url(&value_string(resource, &["lrcUrl"]))?;
    if lyric_url.as_str().is_empty() {
        return Err("当前平台没有可用的 LRC 歌词".to_owned());
    }
    let lyric = get_text(
        lyric_url.as_str(),
        None,
        Some("https://app.c.nf.migu.cn/"),
        Some(MOBILE_USER_AGENT),
    )
    .await?;
    let mut lines = parse_lrc(&lyric);
    if let Ok(translation_url) = validate_migu_lyric_url(&value_string(resource, &["trcUrl"]))
        && !translation_url.as_str().is_empty()
        && let Ok(translation) = get_text(
            translation_url.as_str(),
            None,
            Some("https://app.c.nf.migu.cn/"),
            Some(MOBILE_USER_AGENT),
        )
        .await
    {
        attach_lyric_extra(&mut lines, &translation, LyricExtraKind::Translation);
    }
    Ok(lines)
}

fn validate_migu_lyric_url(value: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(value).map_err(|_| "平台返回了无效的歌词地址".to_owned())?;
    if url.scheme() != "https"
        || url.host_str() != Some("d.musicapp.migu.cn")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("平台返回了不受信任的歌词地址".to_owned());
    }
    Ok(url)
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

async fn get_bytes(
    url: &str,
    query: &[(&str, &str)],
    referer: Option<&str>,
    user_agent: Option<&str>,
) -> Result<Vec<u8>, String> {
    let client = client()?;
    let mut request = client.get(url).query(query);
    if let Some(referer) = referer {
        request = request.header(REFERER, referer);
    }
    if let Some(user_agent) = user_agent {
        request = request.header(USER_AGENT, user_agent);
    }
    let response = request.send().await.map_err(network_error)?;
    read_limited(response).await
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

#[derive(Debug, Clone)]
struct TimedLine {
    time_ms: u64,
    text: String,
}

#[derive(Debug, Clone, Copy)]
enum LyricExtraKind {
    Translation,
    Romanization,
}

fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = parse_timed_lrc(raw)
        .into_iter()
        .map(|line| LyricLine {
            time_ms: line.time_ms,
            text: line.text,
            translation: None,
            romanization: None,
            words: Vec::new(),
        })
        .collect::<Vec<_>>();
    finish_lines(&mut lines)
}

fn parse_timed_lrc(raw: &str) -> Vec<TimedLine> {
    let raw = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let offset_ms = parse_offset(&raw);
    let mut lines = Vec::<TimedLine>::new();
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
            lines.push(TimedLine {
                time_ms: adjusted,
                text: text.clone(),
            });
        }
    }
    lines
}

fn attach_lyric_extra(lines: &mut [LyricLine], raw: &str, kind: LyricExtraKind) {
    if raw.trim().is_empty() || lines.is_empty() {
        return;
    }
    let mut extras = BTreeMap::<u64, Vec<String>>::new();
    for extra in parse_timed_lrc(raw) {
        let text = clean_text(&extra.text);
        if text.is_empty() {
            continue;
        }
        extras.entry(extra.time_ms).or_default().push(text);
    }
    if extras.is_empty() {
        return;
    }

    for line in lines {
        let matched = extras
            .get(&line.time_ms)
            .cloned()
            .or_else(|| nearest_extra(&extras, line.time_ms));
        let Some(values) = matched else {
            continue;
        };
        let mut values = values
            .into_iter()
            .filter(|value| !value.is_empty() && value != &line.text)
            .collect::<Vec<_>>();
        values.dedup();
        if values.is_empty() {
            continue;
        }
        let text = clean_text(&values.join(" / "));
        if text.is_empty() {
            continue;
        }
        match kind {
            LyricExtraKind::Translation => line.translation = Some(text),
            LyricExtraKind::Romanization => line.romanization = Some(text),
        }
    }
}

fn nearest_extra(extras: &BTreeMap<u64, Vec<String>>, time_ms: u64) -> Option<Vec<String>> {
    const MAX_DISTANCE_MS: u64 = 80;
    let before = extras.range(..=time_ms).next_back();
    let after = extras.range(time_ms..).next();
    let before = before
        .map(|(time, value)| (time_ms.saturating_sub(*time), value))
        .filter(|(distance, _)| *distance <= MAX_DISTANCE_MS);
    let after = after
        .map(|(time, value)| (time.saturating_sub(time_ms), value))
        .filter(|(distance, _)| *distance <= MAX_DISTANCE_MS);
    match (before, after) {
        (Some((left, value)), Some((right, _))) if left < right => Some(value.clone()),
        (_, Some((_, value))) => Some(value.clone()),
        (Some((_, value)), None) => Some(value.clone()),
        (None, None) => None,
    }
}

fn parse_netease_yrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in raw.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let raw_line = raw_line.trim();
        if !raw_line.starts_with('[') {
            continue;
        }
        let Some(header_end) = raw_line.find(']') else {
            continue;
        };
        let header = &raw_line[1..header_end];
        let mut header_parts = header.split(',');
        let Some(time_ms) = header_parts
            .next()
            .and_then(|value| value.trim().parse().ok())
        else {
            continue;
        };
        let rest = &raw_line[header_end + 1..];
        let (text, words) = parse_timed_words(
            rest,
            time_ms,
            WordTimingStyle::Absolute,
            WordBrackets::Parentheses,
        );
        let text = clean_text(&text);
        if text.is_empty() {
            continue;
        }
        lines.push(LyricLine {
            time_ms,
            text,
            translation: None,
            romanization: None,
            words,
        });
    }
    finish_lines(&mut lines)
}

#[derive(Debug, Clone, Copy)]
enum WordTimingStyle {
    Absolute,
    Relative,
}

#[derive(Debug, Clone, Copy)]
enum WordBrackets {
    Parentheses,
    AngleBrackets,
}

impl WordBrackets {
    fn open(self) -> char {
        match self {
            Self::Parentheses => '(',
            Self::AngleBrackets => '<',
        }
    }

    fn close(self) -> char {
        match self {
            Self::Parentheses => ')',
            Self::AngleBrackets => '>',
        }
    }
}

fn parse_timed_words(
    raw: &str,
    line_time_ms: u64,
    timing: WordTimingStyle,
    brackets: WordBrackets,
) -> (String, Vec<LyricWord>) {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut cursor = 0;
    let mut leading = String::new();
    while let Some(open_offset) = raw[cursor..].find(brackets.open()) {
        let open = cursor + open_offset;
        let before = &raw[cursor..open];
        if words.is_empty() {
            leading.push_str(before);
        } else if let Some(word) = words.last_mut() {
            word.text.push_str(before);
        }
        let Some(close_offset) = raw[open + 1..].find(brackets.close()) else {
            break;
        };
        let close = open + 1 + close_offset;
        let values = raw[open + 1..close]
            .split(',')
            .filter_map(|value| value.trim().parse::<i64>().ok())
            .collect::<Vec<_>>();
        if values.len() < 2 {
            cursor = close + 1;
            continue;
        }
        let raw_time = values[0].max(0) as u64;
        let start = match timing {
            WordTimingStyle::Absolute => raw_time,
            WordTimingStyle::Relative => line_time_ms.saturating_add(raw_time),
        };
        let duration = u32::try_from(values[1].max(0)).unwrap_or(u32::MAX);
        let next_open = raw[close + 1..]
            .find(brackets.open())
            .map(|offset| close + 1 + offset)
            .unwrap_or(raw.len());
        let text = clean_text_fragment(&raw[close + 1..next_open]);
        if !text.is_empty() && words.len() < MAX_WORDS_PER_LINE {
            words.push(LyricWord {
                time_ms: start,
                duration_ms: duration,
                text,
            });
        }
        cursor = next_open;
    }
    if words.is_empty() {
        return (clean_text(raw), Vec::new());
    }
    let mut text = leading;
    for word in &words {
        text.push_str(&word.text);
    }
    (text, words)
}

fn decode_kugou_krc(content: &str) -> Result<Vec<LyricLine>, String> {
    const KEY: [u8; 16] = [
        0x40, 0x47, 0x61, 0x77, 0x5e, 0x32, 0x74, 0x47, 0x51, 0x36, 0x31, 0x2d, 0xce, 0xd2, 0x6e,
        0x69,
    ];
    let encoded = STANDARD
        .decode(content)
        .map_err(|_| "酷狗歌词内容无法解码".to_owned())?;
    if encoded.len() <= 4 {
        return Err("酷狗歌词内容不完整".to_owned());
    }
    let mut data = encoded[4..].to_vec();
    for (index, byte) in data.iter_mut().enumerate() {
        *byte ^= KEY[index % KEY.len()];
    }
    let inflated = inflate_limited(&data)?;
    let text =
        String::from_utf8(inflated).map_err(|_| "酷狗歌词不是有效的 UTF-8 文本".to_owned())?;
    Ok(parse_kugou_krc_text(&text))
}

fn parse_kugou_krc_text(raw: &str) -> Vec<LyricLine> {
    let raw = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let (translation_lines, romanization_lines, raw) = parse_kugou_language(&raw);
    let mut lines = Vec::new();
    let mut lyric_index = 0;
    for raw_line in raw.lines() {
        let raw_line = raw_line.trim();
        if !raw_line.starts_with('[') {
            continue;
        }
        let Some(header_end) = raw_line.find(']') else {
            continue;
        };
        let header = &raw_line[1..header_end];
        let Some((time_ms, _duration)) = parse_pair(header) else {
            continue;
        };
        let (text, words) = parse_timed_words(
            &raw_line[header_end + 1..],
            time_ms,
            WordTimingStyle::Relative,
            WordBrackets::AngleBrackets,
        );
        let text = clean_text(&text);
        if text.is_empty() {
            continue;
        }
        let translation = translation_lines
            .get(lyric_index)
            .map(|value| clean_text(value))
            .filter(|value| !value.is_empty() && value != &text);
        let romanization = romanization_lines
            .get(lyric_index)
            .map(|value| clean_text(value))
            .filter(|value| !value.is_empty() && value != &text);
        lines.push(LyricLine {
            time_ms,
            text,
            translation,
            romanization,
            words,
        });
        lyric_index += 1;
    }
    finish_lines(&mut lines)
}

fn parse_kugou_language(raw: &str) -> (Vec<String>, Vec<String>, String) {
    let Some(marker) = raw.find("[language:") else {
        return (Vec::new(), Vec::new(), raw.to_owned());
    };
    let value_start = marker + "[language:".len();
    let Some(relative_end) = raw[value_start..].find(']') else {
        return (Vec::new(), Vec::new(), raw.to_owned());
    };
    let value_end = value_start + relative_end;
    let encoded = &raw[value_start..value_end];
    let Ok(decoded) = STANDARD.decode(encoded) else {
        return (Vec::new(), Vec::new(), raw.to_owned());
    };
    let Ok(value) = serde_json::from_slice::<Value>(&decoded) else {
        return (Vec::new(), Vec::new(), raw.to_owned());
    };
    let mut translation = Vec::new();
    let mut romanization = Vec::new();
    if let Some(contents) = value["content"].as_array() {
        for item in contents {
            let lines = language_lines(&item["lyricContent"]);
            match value_u32(&item["type"]) {
                0 => romanization = lines,
                1 => translation = lines,
                _ => {}
            }
        }
    }
    let cleaned = format!(
        "{}{}",
        &raw[..marker],
        &raw[value_end + 1..].trim_start_matches(['\r', '\n'])
    );
    (translation, romanization, cleaned)
}

fn language_lines(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| {
            line.as_array()
                .map(|parts| parts.iter().filter_map(Value::as_str).collect::<String>())
                .or_else(|| line.as_str().map(ToOwned::to_owned))
                .unwrap_or_default()
        })
        .collect()
}

fn decode_kuwo_lyric(raw: &[u8]) -> Result<String, String> {
    let header_end = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| "酷我歌词响应格式不正确".to_owned())?;
    let header = String::from_utf8_lossy(&raw[..header_end]);
    if !header.to_ascii_lowercase().contains("tp=content") {
        return Err("酷我歌词响应格式不正确".to_owned());
    }
    let inflated = inflate_limited(&raw[header_end + 4..])?;
    if !header.to_ascii_lowercase().contains("lrcx=1") {
        return String::from_utf8(inflated).map_err(|_| "酷我歌词不是有效的文本".to_owned());
    }
    let mut decoded = STANDARD
        .decode(String::from_utf8_lossy(&inflated).trim())
        .map_err(|_| "酷我逐字歌词无法解码".to_owned())?;
    for (index, byte) in decoded.iter_mut().enumerate() {
        *byte ^= b"yeelion"[index % 7];
    }
    String::from_utf8(decoded).map_err(|_| "酷我逐字歌词不是有效的 UTF-8 文本".to_owned())
}

fn parse_kuwo_rich_lyric(raw: &str) -> Vec<LyricLine> {
    let raw = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let (start_scale, duration_scale) = raw
        .lines()
        .find_map(|line| {
            let line = line.trim();
            let value = line.strip_prefix("[kuwo:")?.strip_suffix(']')?;
            let value = u32::from_str_radix(value, 8).ok()?;
            Some(((value / 10).max(1), (value % 10).max(1)))
        })
        .unwrap_or((1, 1));
    let mut lines = Vec::<LyricLine>::new();
    let mut indices = BTreeMap::<u64, usize>::new();
    for raw_line in raw.lines() {
        let raw_line = raw_line.trim();
        if raw_line.is_empty() || raw_line.starts_with("[kuwo:") {
            continue;
        }
        let (times, text) = split_time_tags(raw_line);
        if times.is_empty() {
            continue;
        }
        for time_ms in times {
            let (text, words) = parse_kuwo_words(text, time_ms, start_scale, duration_scale);
            let text = clean_text(&text);
            if text.is_empty() {
                continue;
            }
            if let Some(index) = indices.get(&time_ms).copied() {
                if let Some(line) = lines.get_mut(index)
                    && line.text != text
                {
                    line.translation = Some(match line.translation.take() {
                        Some(existing) if existing != text => format!("{existing} / {text}"),
                        _ => text,
                    });
                }
                continue;
            }
            indices.insert(time_ms, lines.len());
            lines.push(LyricLine {
                time_ms,
                text,
                translation: None,
                romanization: None,
                words,
            });
        }
    }
    finish_lines(&mut lines)
}

fn parse_kuwo_words(
    raw: &str,
    line_time_ms: u64,
    start_scale: u32,
    duration_scale: u32,
) -> (String, Vec<LyricWord>) {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut text = String::new();
    let mut cursor = 0;
    while let Some(open_offset) = raw[cursor..].find('<') {
        let open = cursor + open_offset;
        let leading = clean_text_fragment(&raw[cursor..open]);
        if words.is_empty() {
            text.push_str(&leading);
        } else if let Some(previous) = words.last_mut() {
            previous.text.push_str(&leading);
        }
        let Some(close_offset) = raw[open + 1..].find('>') else {
            break;
        };
        let close = open + 1 + close_offset;
        let Some((first, second)) = parse_signed_pair(&raw[open + 1..close]) else {
            cursor = close + 1;
            continue;
        };
        let start =
            first.saturating_add(second).unsigned_abs() / u64::from(start_scale).saturating_mul(2);
        let duration = first.saturating_sub(second).unsigned_abs()
            / u64::from(duration_scale).saturating_mul(2);
        let end = start.saturating_add(duration);
        if let Some(previous) = words.last_mut() {
            let previous: &mut LyricWord = previous;
            let previous_start = previous.time_ms.saturating_sub(line_time_ms);
            if start < previous_start.saturating_add(u64::from(previous.duration_ms)) {
                previous.duration_ms =
                    u32::try_from(start.saturating_sub(previous_start)).unwrap_or_default();
            }
        }
        let next_open = raw[close + 1..]
            .find('<')
            .map(|offset| close + 1 + offset)
            .unwrap_or(raw.len());
        let word_text = clean_text_fragment(&raw[close + 1..next_open]);
        text.push_str(&word_text);
        if !word_text.is_empty() && words.len() < MAX_WORDS_PER_LINE {
            words.push(LyricWord {
                time_ms: line_time_ms.saturating_add(start),
                duration_ms: u32::try_from(end.saturating_sub(start)).unwrap_or(u32::MAX),
                text: word_text,
            });
        }
        cursor = next_open;
    }
    if words.is_empty() {
        return (clean_text(raw), Vec::new());
    }
    (text, words)
}

fn parse_pair(value: &str) -> Option<(u64, u64)> {
    let (first, second) = value.trim().split_once(',')?;
    Some((first.trim().parse().ok()?, second.trim().parse().ok()?))
}

fn parse_signed_pair(value: &str) -> Option<(i64, i64)> {
    let (first, second) = value.trim().split_once(',')?;
    Some((first.trim().parse().ok()?, second.trim().parse().ok()?))
}

fn inflate_limited(raw: &[u8]) -> Result<Vec<u8>, String> {
    let decoder = ZlibDecoder::new(raw);
    let mut output = Vec::new();
    decoder
        .take((MAX_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut output)
        .map_err(|_| "歌词压缩数据无法解压".to_owned())?;
    if output.len() > MAX_RESPONSE_BYTES {
        return Err("音乐平台返回的歌词内容超出允许大小".to_owned());
    }
    Ok(output)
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
    if parts.len() == 3 {
        let minutes = parts[0].trim().parse::<u64>().ok();
        let seconds = parts[1].trim().parse::<u64>().ok();
        let milliseconds = parse_fraction(parts[2].trim());
        if let (Some(minutes), Some(seconds), Some(milliseconds)) = (minutes, seconds, milliseconds)
            && seconds < 60
        {
            return Some(
                minutes
                    .saturating_mul(60)
                    .saturating_add(seconds)
                    .saturating_mul(1000)
                    .saturating_add(milliseconds),
            );
        }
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
    clean_text_fragment(value).trim().to_owned()
}

fn clean_text_fragment(value: &str) -> String {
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
                text: "第一句".to_owned(),
                translation: None,
                romanization: None,
                words: Vec::new(),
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
                text: "A & B".to_owned(),
                translation: None,
                romanization: None,
                words: Vec::new(),
            }]
        );
    }

    #[test]
    fn parses_yrc_words_and_attaches_extended_lyrics() {
        let mut lines = parse_netease_yrc("[1000,1000](1000,200,0)你(1200,300,0)好");
        attach_lyric_extra(&mut lines, "[00:01.00]Hello", LyricExtraKind::Translation);
        attach_lyric_extra(&mut lines, "[00:01.00]ni hao", LyricExtraKind::Romanization);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "你好");
        assert_eq!(lines[0].translation.as_deref(), Some("Hello"));
        assert_eq!(lines[0].romanization.as_deref(), Some("ni hao"));
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[1].time_ms, 1200);
        assert_eq!(lines[0].words[1].duration_ms, 300);
    }

    #[test]
    fn prefers_netease_yrc_extras_when_yrc_is_available() {
        let body = serde_json::json!({
            "yrc": {
                "lyric": "[41190,2730](41190,60,0)S(41250,210,0)ó(41460,120,0)lo"
            },
            "lrc": {
                "lyric": "[00:42.030]Sólo"
            },
            "ytlrc": {
                "lyric": "[00:41.190]逐字翻译"
            },
            "tlyric": {
                "lyric": "[00:42.030]旧翻译"
            },
            "yromalrc": {
                "lyric": "[00:41.190]so lo"
            },
            "romalrc": {
                "lyric": "[00:42.030]old roma"
            }
        });
        let lines = parse_netease_lyrics(&body);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Sólo");
        assert_eq!(lines[0].translation.as_deref(), Some("逐字翻译"));
        assert_eq!(lines[0].romanization.as_deref(), Some("so lo"));
    }

    #[test]
    fn parses_kugou_krc_words_and_language_lines() {
        let language = STANDARD.encode(
            serde_json::json!({
                "content": [
                    { "type": 0, "lyricContent": [["ni ", "hao"]] },
                    { "type": 1, "lyricContent": [["你", "好"]] }
                ]
            })
            .to_string(),
        );
        let lines = parse_kugou_krc_text(&format!(
            "[0,1000]<0,300,0>你<300,300,0>好<600,100,0> <700,100,0>world\n[language:{language}]"
        ));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "你好 world");
        assert_eq!(lines[0].translation.as_deref(), Some("你好"));
        assert_eq!(lines[0].romanization.as_deref(), Some("ni hao"));
        assert_eq!(lines[0].words.len(), 4);
        assert_eq!(lines[0].words[1].time_ms, 300);
    }

    #[test]
    fn parses_kuwo_rich_words_and_duplicate_translation() {
        let lines = parse_kuwo_rich_lyric(
            "[kuwo:076]\n[00:01.000]<376,-376>给<1504,752>我\n[00:01.000]Give me",
        );
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "给我");
        assert_eq!(lines[0].translation.as_deref(), Some("Give me"));
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[0].time_ms, 1000);
        assert_eq!(lines[0].words[1].time_ms, 1188);
    }

    #[test]
    fn rejects_unusable_ids_and_oversized_input() {
        assert!(validate_id("../bad", "歌曲编号").is_err());
        assert!(validate_id("abc_123", "歌曲编号").is_err());
        assert!(validate_text("", "歌曲标题", MAX_TITLE_CHARS, false).is_err());
        assert!(parse_lrc("plain text without timestamps").is_empty());
    }
}
