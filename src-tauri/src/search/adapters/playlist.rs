use super::base::{artist_names, parse_u32, value_string, value_u32};
use crate::search::models::CoverRef;
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const PAGE_SIZE: u32 = 50;
const MAX_BODY: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Kw,
    Kg,
    Tx,
    Wy,
    Mg,
}

#[derive(Serialize)]
pub struct Track {
    id: String,
    title: String,
    artist: String,
    album: String,
    duration_seconds: u32,
    cover: Option<CoverRef>,
}

#[derive(Serialize)]
pub struct TrackPage {
    tracks: Vec<Track>,
    next_page: Option<u32>,
}

async fn read_body(request: RequestBuilder) -> Result<Vec<u8>, String> {
    let mut response = request
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|err| format!("歌单请求失败：{}", err.without_url()))?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "歌单数据传输中断")? {
        if chunk.len() > MAX_BODY - body.len() {
            return Err("歌单数据超过大小限制".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[tauri::command]
pub async fn load_playlist_tracks(
    source: Source,
    id: String,
    page: u32,
) -> Result<TrackPage, String> {
    if id.is_empty()
        || id.len() > 20
        || !id.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=10000).contains(&page)
    {
        return Err("歌单编号或页码无效".into());
    }
    let client = Client::builder()
        .user_agent("StrMusic/0.1")
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "无法创建歌单请求")?;
    let paged = matches!(source, Source::Kw | Source::Mg);
    if !paged && page != 1 {
        return Err("此歌单不支持指定页码".into());
    }
    let request = match source {
        Source::Kw => client.get(format!("https://nplserver.kuwo.cn/pl.svc?op=getlistinfo&pid={id}&pn={}&rn={PAGE_SIZE}&encode=utf8&keyset=pl2012&identity=kuwo&pcmp4=1&vipver=MUSIC_9.0.5.0_W1&newver=1", page-1)),
        Source::Mg => client.get(format!("https://app.c.nf.migu.cn/MIGUM3.0/resource/playlist/song/v2.0?playlistId={id}&pageNo={page}&pageSize={PAGE_SIZE}")),
        Source::Tx => client.get(format!("https://c.y.qq.com/qzone/fcg-bin/fcg_ucc_getcdinfo_byids_cp.fcg?type=1&json=1&utf8=1&onlysong=0&new_format=1&disstid={id}&format=json&inCharset=utf8&outCharset=utf-8&platform=yqq.json")).header(reqwest::header::REFERER,"https://y.qq.com/"),
        Source::Wy => client.get(format!("https://music.163.com/api/playlist/detail?id={id}")),
        Source::Kg => client.get(format!("https://www.kugou.com/yy/special/single/{id}.html")),
    };
    let body = read_body(request).await?;
    let (rows, total) = parse_list(source, &body)?;
    let next_page =
        (paged && !rows.is_empty() && total.is_some_and(|count| count > page * PAGE_SIZE))
            .then_some(page + 1);
    let tracks = rows.iter().filter_map(|row| track(source, row)).collect();
    Ok(TrackPage { tracks, next_page })
}

fn parse_list(source: Source, body: &[u8]) -> Result<(Vec<Value>, Option<u32>), String> {
    let text = String::from_utf8_lossy(body);
    if matches!(source, Source::Kg) {
        let (_, data) = text
            .split_once("var data=")
            .ok_or("酷狗未返回公开曲目列表")?;
        let mut decoder = serde_json::Deserializer::from_str(data.trim_start());
        let rows = Vec::<Value>::deserialize(&mut decoder).map_err(|_| "无法读取酷狗曲目列表")?;
        return Ok((rows, None));
    }
    let mut json: Value = serde_json::from_str(&text).map_err(|_| "无法解析平台返回的歌单")?;
    let (list_path, total) = match source {
        Source::Kw if json["result"] == "ok" => ("/musiclist", parse_u32(&json["total"])),
        Source::Mg if json["code"] == "000000" => {
            ("/data/songList", parse_u32(&json["data"]["totalCount"]))
        }
        Source::Tx if json["code"] == 0 => ("/cdlist/0/songlist", None),
        Source::Wy if json["code"] == 200 => ("/result/tracks", None),
        _ => return Err("歌单不存在、未公开或平台暂不可用".into()),
    };
    let rows = json
        .pointer_mut(list_path)
        .and_then(Value::as_array_mut)
        .ok_or("平台未返回曲目列表")?;
    Ok((std::mem::take(rows), total))
}

fn track(source: Source, row: &Value) -> Option<Track> {
    let field = |key: &str| value_string(row, &[key]);
    let (id, title, artist, album, seconds, cover) = match source {
        Source::Kw => (
            field("id"),
            field("name"),
            field("artist"),
            field("album"),
            value_u32(&row["duration"]),
            CoverRef::image(value_string(row, &["albumpic", "musicPic", "artistPic"])),
        ),
        Source::Mg => {
            let url = value_string(row, &["img2", "img1"]);
            let url = if url.starts_with("/data/") {
                format!("https://d.musicapp.migu.cn{url}")
            } else {
                url
            };
            (
                field("songId"),
                field("songName"),
                artist_names(&row["singerList"]),
                field("album"),
                value_u32(&row["duration"]),
                CoverRef::image(url),
            )
        }
        Source::Tx => {
            let mid = value_string(&row["album"], &["mid"]);
            let cover = (!mid.is_empty() && mid.bytes().all(|byte| byte.is_ascii_alphanumeric()))
                .then(|| CoverRef::Image {
                    url: format!("https://y.gtimg.cn/music/photo_new/T002R150x150M000{mid}.jpg"),
                });
            (
                field("mid"),
                field("title"),
                artist_names(&row["singer"]),
                value_string(&row["album"], &["name"]),
                value_u32(&row["interval"]),
                cover,
            )
        }
        Source::Wy => (
            field("id"),
            field("name"),
            artist_names(&row["artists"]),
            value_string(&row["album"], &["name"]),
            value_u32(&row["duration"]) / 1000,
            CoverRef::image(value_string(&row["album"], &["picUrl"])),
        ),
        Source::Kg => {
            let hash = field("hash");
            (
                field("album_audio_id"),
                field("songname"),
                field("singername"),
                field("album_name"),
                value_u32(&row["timelength"]) / 1000,
                (!hash.is_empty()).then_some(CoverRef::Kugou { hash }),
            )
        }
    };
    (!title.is_empty()).then_some(Track {
        id,
        title,
        artist,
        album,
        duration_seconds: seconds,
        cover,
    })
}
