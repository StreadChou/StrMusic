use super::models::{CoverRef, PlaybackMeta, SourceId};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, Url, header::CONTENT_TYPE, redirect::Policy};
use serde::Deserialize;
use serde_json::Value;
use std::{sync::OnceLock, time::Duration};

const MAX_IMAGE_BYTES: usize = 1024 * 1024;
const MAX_MIGU_IMAGE_BYTES: usize = 4 * MAX_IMAGE_BYTES;
const MAX_QQ_PLAYLIST_IMAGE_BYTES: usize = 2 * MAX_IMAGE_BYTES;
const MAX_COVER_METADATA_BYTES: usize = 2 * 1024 * 1024;
const KUGOU_DETAILS_URL: &str = "https://m.kugou.com/app/i/getSongInfo.php";
const KUWO_COVER_URL: &str = "https://artistpicserver.kuwo.cn/pic.web";
const MIGU_SEARCH_URL: &str = "https://app.c.nf.migu.cn/MIGUM2.0/v1.0/content/search_all.do";
const HIGH_RES_COVER_SIZE: &str = "800";
const NETEASE_THUMBNAIL_COVER_SIZE: &str = "640";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackCoverRequest {
    pub source: String,
    pub track: TrackCoverTrack,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackCoverTrack {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub cover: Option<CoverRef>,
    #[serde(default)]
    pub playback: Option<PlaybackMeta>,
}

pub async fn load_search_cover(cover: CoverRef) -> Option<String> {
    let client = image_client()?;
    match cover {
        CoverRef::Image { url } => load_thumbnail_image(client, &url).await,
        CoverRef::Kugou { hash } => load_kugou_cover(client, &hash, "150").await,
    }
}

pub async fn load_track_cover(request: TrackCoverRequest) -> Option<String> {
    let source = SourceId::parse(request.source.trim())?;
    let track = request.track;
    let client = image_client()?;
    if let Some(image) = load_platform_high_res_cover(client, source, &track).await {
        return Some(image);
    }
    load_fallback_cover(client, source, track.cover).await
}

fn image_client() -> Option<&'static Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .user_agent("StrMusic/0.1")
                .timeout(Duration::from_secs(5))
                .redirect(Policy::custom(|attempt| {
                    let target = attempt.url();
                    if attempt.previous().len() == 1
                        && attempt.previous()[0].host_str() == Some("y.gtimg.cn")
                        && target.host_str() == Some("y.gtimg.cn")
                        && target.scheme() == "https"
                        && target.username().is_empty()
                        && target.password().is_none()
                        && target.port().is_none()
                    {
                        attempt.follow()
                    } else {
                        attempt.stop()
                    }
                }))
                .build()
                .ok()
        })
        .as_ref()
}

async fn load_platform_high_res_cover(
    client: &Client,
    source: SourceId,
    track: &TrackCoverTrack,
) -> Option<String> {
    match source {
        SourceId::Qq => {
            let album_mid = track.playback.as_ref()?.album_mid.as_deref()?;
            if !is_ascii_identifier(album_mid) {
                return None;
            }
            let url = format!(
                "https://y.gtimg.cn/music/photo_new/T002R{HIGH_RES_COVER_SIZE}x{HIGH_RES_COVER_SIZE}M000{album_mid}.jpg"
            );
            load_original_image(client, &url).await
        }
        SourceId::Kugou => {
            let hash = track.playback.as_ref()?.hash.as_deref()?;
            load_kugou_cover(client, hash, HIGH_RES_COVER_SIZE).await
        }
        SourceId::Kuwo => load_kuwo_cover(client, &track.id).await,
        SourceId::Migu => load_migu_cover(client, track).await,
        SourceId::Netease => None,
    }
}

async fn load_fallback_cover(
    client: &Client,
    source: SourceId,
    cover: Option<CoverRef>,
) -> Option<String> {
    match cover? {
        CoverRef::Image { url } => {
            let upgraded = match source {
                SourceId::Qq => upgrade_qq_cover_url(&url, HIGH_RES_COVER_SIZE),
                SourceId::Kugou => upgrade_path_size(&url, "/stdmusic/", HIGH_RES_COVER_SIZE),
                SourceId::Kuwo => upgrade_path_size(&url, "/star/albumcover/", HIGH_RES_COVER_SIZE),
                SourceId::Netease | SourceId::Migu => None,
            };
            load_original_image(client, upgraded.as_deref().unwrap_or(&url)).await
        }
        CoverRef::Kugou { hash } => load_kugou_cover(client, &hash, HIGH_RES_COVER_SIZE).await,
    }
}

async fn load_kugou_cover(client: &Client, hash: &str, size: &str) -> Option<String> {
    if hash.len() != 32 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let response = client
        .get(KUGOU_DETAILS_URL)
        .query(&[("cmd", "playInfo"), ("hash", hash)])
        .send()
        .await
        .ok()?;
    let bytes = read_limited(response, MAX_COVER_METADATA_BYTES).await?;
    let details: Value = serde_json::from_slice(&bytes).ok()?;
    for field in ["album_img", "imgUrl"] {
        if let Some(url) = details[field].as_str()
            && let Some(image) = load_original_image(client, &url.replace("{size}", size)).await
        {
            return Some(image);
        }
    }
    None
}

async fn load_kuwo_cover(client: &Client, id: &str) -> Option<String> {
    let id = id.trim();
    if id.is_empty() || id.len() > 24 || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let response = client
        .get(KUWO_COVER_URL)
        .query(&[
            ("corp", "kuwo"),
            ("type", "rid_pic"),
            ("pictype", HIGH_RES_COVER_SIZE),
            ("size", HIGH_RES_COVER_SIZE),
            ("rid", id),
        ])
        .send()
        .await
        .ok()?;
    let bytes = read_limited(response, 4096).await?;
    let url = std::str::from_utf8(&bytes).ok()?.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    load_original_image(client, url).await
}

async fn load_migu_cover(client: &Client, track: &TrackCoverTrack) -> Option<String> {
    let title = query_text(&track.title);
    if title.is_empty() {
        return None;
    }
    let artist = query_text(&track.artist);
    let query = if artist.is_empty() {
        title
    } else {
        format!("{title} {artist}")
    };
    let response = client
        .get(MIGU_SEARCH_URL)
        .query(&[
            ("text", query.as_str()),
            ("pageNo", "1"),
            ("pageSize", "10"),
            ("searchSwitch", r#"{"song":1}"#),
            ("isCopyright", "1"),
            ("isCorrect", "1"),
            ("sort", "0"),
        ])
        .send()
        .await
        .ok()?;
    let bytes = read_limited(response, MAX_COVER_METADATA_BYTES).await?;
    let body: Value = serde_json::from_slice(&bytes).ok()?;
    let groups = body["songResultData"]["resultList"].as_array()?;
    for group in groups {
        let rows = group
            .as_array()
            .map_or_else(|| std::slice::from_ref(group), Vec::as_slice);
        for row in rows {
            if !migu_track_matches(row, track) {
                continue;
            }
            if let Some(url) = migu_best_image(row) {
                return load_original_image(client, url).await;
            }
        }
    }
    None
}

fn migu_track_matches(row: &Value, track: &TrackCoverTrack) -> bool {
    let id = track.id.trim();
    if !id.is_empty()
        && ["copyrightId", "songId", "id"]
            .iter()
            .any(|key| row[*key].as_str() == Some(id))
    {
        return true;
    }
    let row_title = row["name"]
        .as_str()
        .or_else(|| row["songName"].as_str())
        .map(str::trim);
    if row_title != Some(track.title.trim()) {
        return false;
    }
    let artist = track.artist.trim();
    let album = track.album.trim();
    let album_matches = album.is_empty()
        || match row["album"].as_str() {
            Some(row_album) => row_album.trim().is_empty() || row_album.trim() == album,
            None => true,
        };
    album_matches && (artist.is_empty() || migu_singer_text(row).contains(artist))
}

fn migu_singer_text(row: &Value) -> String {
    if let Some(singer) = row["singer"].as_str() {
        return singer.to_owned();
    }
    row["singers"]
        .as_array()
        .map(|singers| {
            singers
                .iter()
                .filter_map(|singer| singer["name"].as_str())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default()
}

fn migu_best_image(row: &Value) -> Option<&str> {
    let images = row["albumImgs"]
        .as_array()
        .filter(|images| !images.is_empty())
        .or_else(|| {
            row["imgItems"]
                .as_array()
                .filter(|images| !images.is_empty())
        })?;
    images
        .iter()
        .filter_map(|image| {
            let url = image["img"].as_str()?;
            let size = image["imgSizeType"].as_str().unwrap_or_default();
            Some((size, url))
        })
        .max_by_key(|(size, _)| *size)
        .map(|(_, url)| url)
}

fn query_text(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(160)
        .collect()
}

fn is_ascii_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn upgrade_qq_cover_url(value: &str, size: &str) -> Option<String> {
    let marker = value.rfind('R')?;
    let dimensions = &value[marker + 1..];
    let (width, remainder) = dimensions.split_once('x')?;
    let (height, suffix) = remainder.split_once('M')?;
    if width.is_empty()
        || height.is_empty()
        || !width.bytes().all(|byte| byte.is_ascii_digit())
        || !height.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some(format!("{}R{size}x{size}M{suffix}", &value[..marker]))
}

fn upgrade_path_size(value: &str, marker: &str, size: &str) -> Option<String> {
    let start = value.find(marker)? + marker.len();
    let end = start + value[start..].find('/')?;
    let current = &value[start..end];
    if current.is_empty() || !current.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(format!("{}{size}{}", &value[..start], &value[end..]))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageVariant {
    Thumbnail,
    Original,
}

fn image_url(value: &str, variant: ImageVariant) -> Option<Url> {
    let mut url = Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = url.host_str()?;
    match host {
        "p1.music.126.net" | "p2.music.126.net" | "p3.music.126.net" | "p4.music.126.net" => {
            if variant == ImageVariant::Thumbnail {
                url.set_query(Some(&format!(
                    "param={NETEASE_THUMBNAIL_COVER_SIZE}y{NETEASE_THUMBNAIL_COVER_SIZE}"
                )));
            } else {
                url.set_query(None);
            }
        }
        "img1.kuwo.cn"
        | "img2.kuwo.cn"
        | "img3.kuwo.cn"
        | "img4.kuwo.cn"
        | "kwimg1.kuwo.cn"
        | "kwimg2.kuwo.cn"
        | "kwimg3.kuwo.cn"
        | "kwimg4.kuwo.cn"
        | "imge.kugou.com"
        | "c1.kgimg.com"
        | "singerimg.kugou.com"
        | "p.qpic.cn"
        | "qpic.y.qq.com"
        | "music-file.y.qq.com"
        | "y.gtimg.cn"
        | "d.musicapp.migu.cn" => {}
        "img1.kwcdn.kuwo.cn" => url.set_host(Some("img1.kuwo.cn")).ok()?,
        "img2.kwcdn.kuwo.cn" => url.set_host(Some("img2.kuwo.cn")).ok()?,
        "img3.kwcdn.kuwo.cn" => url.set_host(Some("img3.kuwo.cn")).ok()?,
        "img4.kwcdn.kuwo.cn" => url.set_host(Some("img4.kuwo.cn")).ok()?,
        _ => return None,
    }
    url.set_scheme("https").ok()?;
    url.set_fragment(None);
    Some(url)
}

async fn load_thumbnail_image(client: &Client, value: &str) -> Option<String> {
    load_image(client, value, ImageVariant::Thumbnail).await
}

async fn load_original_image(client: &Client, value: &str) -> Option<String> {
    load_image(client, value, ImageVariant::Original).await
}

async fn load_image(client: &Client, value: &str, variant: ImageVariant) -> Option<String> {
    let url = image_url(value, variant)?;
    let limit = match url.host_str() {
        Some("d.musicapp.migu.cn") => MAX_MIGU_IMAGE_BYTES,
        Some("music-file.y.qq.com") => MAX_QQ_PLAYLIST_IMAGE_BYTES,
        _ => MAX_IMAGE_BYTES,
    };
    let response = client.get(url).send().await.ok()?;
    let mime = match response
        .headers()
        .get(CONTENT_TYPE)?
        .to_str()
        .ok()?
        .split(';')
        .next()?
        .trim()
    {
        "image/jpeg" | "image/jpg" => "image/jpeg",
        "image/png" => "image/png",
        "image/webp" => "image/webp",
        "image/gif" => "image/gif",
        _ => return None,
    };
    let bytes = read_limited(response, limit).await?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

async fn read_limited(mut response: reqwest::Response, limit: usize) -> Option<Vec<u8>> {
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|len| len > limit as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > limit - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    (!bytes.is_empty()).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::{ImageVariant, image_url, upgrade_path_size, upgrade_qq_cover_url};

    #[test]
    fn upgrades_qq_cover_dimensions() {
        assert_eq!(
            upgrade_qq_cover_url(
                "https://y.gtimg.cn/music/photo_new/T002R150x150M000abc.jpg",
                "800"
            ),
            Some("https://y.gtimg.cn/music/photo_new/T002R800x800M000abc.jpg".to_owned())
        );
    }

    #[test]
    fn upgrades_cover_path_size() {
        assert_eq!(
            upgrade_path_size(
                "https://imge.kugou.com/stdmusic/150/20230920/cover.jpg",
                "/stdmusic/",
                "800"
            ),
            Some("https://imge.kugou.com/stdmusic/800/20230920/cover.jpg".to_owned())
        );
    }

    #[test]
    fn uses_high_resolution_netease_thumbnails() {
        let url = image_url(
            "https://p1.music.126.net/example/cover.jpg?param=120y120",
            ImageVariant::Thumbnail,
        )
        .expect("valid NetEase cover URL");
        assert_eq!(url.query(), Some("param=640y640"));
    }
}
