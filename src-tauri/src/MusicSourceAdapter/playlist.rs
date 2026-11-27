use super::base::{artist_names, parse_u32, value_string, value_u32};
use crate::MusicSourceAdapter::models::{CoverRef, PlaybackMeta, SourceId};
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

const PAGE_SIZE: u32 = 50;
const MAX_BODY: usize = 16 * 1024 * 1024;
const MAX_FORK_TRACKS: usize = 5000;

#[derive(Serialize)]
pub struct Track {
    id: String,
    title: String,
    artist: String,
    album: String,
    duration_seconds: u32,
    cover: Option<CoverRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    playback: Option<PlaybackMeta>,
}

#[derive(Serialize)]
pub struct TrackPage {
    tracks: Vec<Track>,
    next_page: Option<u32>,
}

#[derive(Serialize)]
pub struct PlaylistTrackList {
    pub tracks: Vec<Track>,
    pub total: usize,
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

pub async fn load_playlist_tracks(
    source: SourceId,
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
    let paged = !matches!(source, SourceId::Qq);
    let page_size = if matches!(source, SourceId::Kugou) {
        500
    } else {
        PAGE_SIZE
    };
    if !paged && page != 1 {
        return Err("此歌单不支持指定页码".into());
    }
    let request = match source {
        SourceId::Kuwo => client.get(format!("https://nplserver.kuwo.cn/pl.svc?op=getlistinfo&pid={id}&pn={}&rn={PAGE_SIZE}&encode=utf8&keyset=pl2012&identity=kuwo&pcmp4=1&vipver=MUSIC_9.0.5.0_W1&newver=1", page-1)),
        SourceId::Migu => client.get(format!("https://app.c.nf.migu.cn/MIGUM3.0/resource/playlist/song/v2.0?playlistId={id}&pageNo={page}&pageSize={PAGE_SIZE}")),
        SourceId::Qq => client.get(format!("https://c.y.qq.com/qzone/fcg-bin/fcg_ucc_getcdinfo_byids_cp.fcg?type=1&json=1&utf8=1&onlysong=0&new_format=1&disstid={id}&format=json&inCharset=utf8&outCharset=utf-8&platform=yqq.json")).header(reqwest::header::REFERER,"https://y.qq.com/"),
        SourceId::Netease => return netease_tracks(&client, &id, page).await,
        SourceId::Kugou => client.get(format!("https://mobiles.kugou.com/api/v3/special/song?specialid={id}&page={page}&pagesize={page_size}&version=9108&plat=0")),
    };
    let body = read_body(request).await?;
    let (rows, total) = parse_list(source, &body)?;
    let next_page =
        (paged && !rows.is_empty() && total.is_some_and(|count| count > page * page_size))
            .then_some(page + 1);
    let tracks = rows.iter().filter_map(|row| track(source, row)).collect();
    Ok(TrackPage { tracks, next_page })
}

pub async fn load_all_playlist_tracks(
    source: SourceId,
    id: String,
) -> Result<PlaylistTrackList, String> {
    let mut tracks = Vec::new();
    let mut page = Some(1);
    while let Some(current_page) = page {
        let result = load_playlist_tracks(source, id.clone(), current_page).await?;
        tracks.extend(result.tracks);
        if tracks.len() > MAX_FORK_TRACKS {
            return Err(format!(
                "歌单超过 {MAX_FORK_TRACKS} 首歌曲，暂不支持完整 Fork"
            ));
        }
        page = result.next_page;
    }
    Ok(PlaylistTrackList {
        total: tracks.len(),
        tracks,
    })
}

#[derive(Deserialize, Serialize)]
struct SongId {
    id: u64,
}

async fn netease_tracks(client: &Client, id: &str, page: u32) -> Result<TrackPage, String> {
    const TRACKS_PER_PAGE: usize = 1000;
    const DETAIL_BATCH: usize = 100;

    #[derive(Deserialize)]
    struct Manifest {
        #[serde(rename = "trackIds")]
        track_ids: Vec<SongId>,
    }
    #[derive(Deserialize)]
    struct PlaylistResponse {
        code: i32,
        playlist: Option<Manifest>,
    }

    let request = client
        .get("https://music.163.com/api/v3/playlist/detail")
        .query(&[("id", id), ("n", "0"), ("s", "0")]);
    let response: PlaylistResponse = serde_json::from_slice(&read_body(request).await?)
        .map_err(|_| "无法解析网易云歌单曲目编号")?;
    let manifest = response
        .playlist
        .filter(|_| response.code == 200)
        .ok_or("网易云歌单不存在、未公开或暂不可用")?;
    let start = (page as usize - 1) * TRACKS_PER_PAGE;
    let mut tracks = Vec::new();
    let end = (start + TRACKS_PER_PAGE).min(manifest.track_ids.len());
    for batch in manifest
        .track_ids
        .get(start..end)
        .unwrap_or_default()
        .chunks(DETAIL_BATCH)
    {
        let ids = serde_json::to_string(batch).map_err(|_| "无法生成网易云曲目请求")?;
        let request = client
            .get("https://music.163.com/api/v3/song/detail")
            .query(&[("c", ids)]);
        let response: Value = serde_json::from_slice(&read_body(request).await?)
            .map_err(|_| "无法解析网易云歌曲详情")?;
        let songs = response["songs"]
            .as_array()
            .filter(|_| response["code"] == 200)
            .ok_or("网易云歌曲详情暂不可用")?;
        let by_id: HashMap<_, _> = songs
            .iter()
            .filter_map(|song| Some((song["id"].as_u64()?, song)))
            .collect();
        tracks.extend(
            batch
                .iter()
                .filter_map(|entry| track(SourceId::Netease, by_id.get(&entry.id)?)),
        );
    }
    Ok(TrackPage {
        tracks,
        next_page: (start + TRACKS_PER_PAGE < manifest.track_ids.len()).then_some(page + 1),
    })
}

fn parse_list(source: SourceId, body: &[u8]) -> Result<(Vec<Value>, Option<u32>), String> {
    let text = String::from_utf8_lossy(body);
    let mut json: Value = serde_json::from_str(&text).map_err(|_| "无法解析平台返回的歌单")?;
    let (list_path, total) = match source {
        SourceId::Kugou if json["errcode"] == 0 => (
            "/data/info",
            Some(parse_u32(&json["data"]["total"]).ok_or("酷狗未返回歌单总数")?),
        ),
        SourceId::Kuwo if json["result"] == "ok" => ("/musiclist", parse_u32(&json["total"])),
        SourceId::Migu if json["code"] == "000000" => {
            ("/data/songList", parse_u32(&json["data"]["totalCount"]))
        }
        SourceId::Qq if json["code"] == 0 => ("/cdlist/0/songlist", None),
        _ => return Err("歌单不存在、未公开或平台暂不可用".into()),
    };
    let rows = json
        .pointer_mut(list_path)
        .and_then(Value::as_array_mut)
        .ok_or("平台未返回曲目列表")?;
    Ok((std::mem::take(rows), total))
}

fn track(source: SourceId, row: &Value) -> Option<Track> {
    let field = |key: &str| value_string(row, &[key]);
    let (id, title, artist, album, seconds, cover, playback) = match source {
        SourceId::Kuwo => (
            field("id"),
            field("name"),
            field("artist"),
            field("album"),
            value_u32(&row["duration"]),
            CoverRef::image(value_string(row, &["albumpic", "musicPic", "artistPic"])),
            None,
        ),
        SourceId::Migu => {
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
                PlaybackMeta {
                    song_id: Some(field("songId")),
                    copyright_id: Some(field("copyrightId")),
                    ..PlaybackMeta::default()
                }
                .into_option(),
            )
        }
        SourceId::Qq => {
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
                PlaybackMeta {
                    song_id: Some(field("id")),
                    str_media_mid: Some(value_string(&row["file"], &["media_mid"])),
                    album_mid: (!mid.is_empty()).then_some(mid),
                    ..PlaybackMeta::default()
                }
                .into_option(),
            )
        }
        SourceId::Netease => (
            field("id"),
            field("name"),
            artist_names(&row["ar"]),
            value_string(&row["al"], &["name"]),
            value_u32(&row["dt"]) / 1000,
            CoverRef::image(value_string(&row["al"], &["picUrl"])),
            None,
        ),
        SourceId::Kugou => {
            let hash = field("hash");
            let filename = field("filename");
            let (artist, title) = filename.split_once(" - ").unwrap_or(("", &filename));
            (
                value_string(row, &["album_audio_id", "audio_id", "hash"]),
                title.trim().to_owned(),
                artist.trim().to_owned(),
                value_string(row, &["album_name", "remark"]),
                value_u32(&row["duration"]),
                (!hash.is_empty()).then_some(CoverRef::Kugou { hash }),
                PlaybackMeta {
                    hash: Some(field("hash")),
                    album_audio_id: Some(value_string(row, &["album_audio_id", "audio_id"])),
                    ..PlaybackMeta::default()
                }
                .into_option(),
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
        playback,
    })
}
