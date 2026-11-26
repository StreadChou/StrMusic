use super::models::CoverRef;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, Url, header::CONTENT_TYPE, redirect::Policy};
use serde_json::Value;
use std::{sync::OnceLock, time::Duration};

const MAX_IMAGE_BYTES: usize = 1024 * 1024;
const MAX_MIGU_IMAGE_BYTES: usize = 4 * MAX_IMAGE_BYTES;
const MAX_QQ_PLAYLIST_IMAGE_BYTES: usize = 2 * MAX_IMAGE_BYTES;
const KUGOU_DETAILS_URL: &str = "https://m.kugou.com/app/i/getSongInfo.php";

pub async fn load_search_cover(cover: CoverRef) -> Option<String> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    let client = CLIENT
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
        .as_ref()?;

    match cover {
        CoverRef::Image { url } => load_image(client, &url).await,
        CoverRef::Kugou { hash } => {
            if hash.len() != 32 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            let response = client
                .get(KUGOU_DETAILS_URL)
                .query(&[("cmd", "playInfo"), ("hash", &hash)])
                .send()
                .await
                .ok()?;
            let bytes = read_limited(response, MAX_IMAGE_BYTES).await?;
            let details: Value = serde_json::from_slice(&bytes).ok()?;
            for field in ["album_img", "imgUrl"] {
                if let Some(url) = details[field].as_str()
                    && let Some(image) = load_image(client, &url.replace("{size}", "150")).await
                {
                    return Some(image);
                }
            }
            None
        }
    }
}

fn image_url(value: &str) -> Option<Url> {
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
            url.set_query(Some("param=120y120"));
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

async fn load_image(client: &Client, value: &str) -> Option<String> {
    let url = image_url(value)?;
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
