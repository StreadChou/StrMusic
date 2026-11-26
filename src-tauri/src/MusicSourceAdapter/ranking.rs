use super::{
    base::{artist_names, value_string, value_u32},
    models::{
        CoverRef, MAX_RANKING_PAGE_SIZE, MAX_RANKING_TRACKS, PlaybackMeta, RankingBoard,
        RankingCatalog, RankingTrack, RankingTrackList, RankingTrackPage, SourceId,
    },
};
use reqwest::{Client, RequestBuilder, header::REFERER};
use serde_json::Value;
use std::{collections::HashSet, time::Duration};

const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_PAGE: u32 = 10_000;
const MAX_BOARD_ID_LENGTH: usize = 20;

const KUWO_BOARD_LIST_URL: &str =
    "https://qukudata.kuwo.cn/q.k?op=query&cont=tree&node=2&pn=0&rn=1000&fmt=json&level=2";
const KUWO_BOARD_DETAIL_URL: &str = "https://kbangserver.kuwo.cn/ksong.s";
const KUGOU_BOARD_LIST_URL: &str = "https://mobiles.kugou.com/api/v5/rank/list";
const KUGOU_BOARD_DETAIL_URL: &str = "https://mobiles.kugou.com/api/v3/rank/song";
const QQ_BOARD_LIST_URL: &str = "https://c.y.qq.com/v8/fcg-bin/fcg_myqq_toplist.fcg?g_tk=1928093487&inCharset=utf-8&outCharset=utf-8&notice=0&format=json&uin=0&needNewCode=1&platform=h5";
const QQ_BOARD_DETAIL_URL: &str = "https://c.y.qq.com/v8/fcg-bin/fcg_v8_toplist_cp.fcg";
const NETEASE_BOARD_LIST_URL: &str = "https://music.163.com/api/toplist";
const NETEASE_BOARD_DETAIL_URL: &str = "https://music.163.com/api/playlist/detail";
const MIGU_BOARD_LIST_URL: &str = "https://app.c.nf.migu.cn/pc/bmw/rank/rank-index/v1.0";
const MIGU_BOARD_DETAIL_URL: &str =
    "https://app.c.nf.migu.cn/MIGUM2.0/v1.0/content/querycontentbyId.do";

pub async fn load_boards(source: SourceId) -> Result<RankingCatalog, String> {
    let client = client()?;
    let boards = match source {
        SourceId::Kuwo => kuwo_boards(&client).await?,
        SourceId::Kugou => kugou_boards(&client).await?,
        SourceId::Qq => qq_boards(&client).await?,
        SourceId::Netease => netease_boards(&client).await?,
        SourceId::Migu => migu_boards(&client).await?,
    };
    if boards.is_empty() {
        return Err(format!("{}暂未返回可用榜单", source_name(source)));
    }
    Ok(RankingCatalog {
        source: source.as_id().to_owned(),
        source_name: source_name(source).to_owned(),
        boards,
    })
}

pub async fn load_tracks(
    source: SourceId,
    board_id: &str,
    page: u32,
    page_size: u32,
) -> Result<RankingTrackPage, String> {
    if !valid_board_id(board_id) {
        return Err("榜单编号无效".to_owned());
    }
    if !(1..=MAX_PAGE).contains(&page) {
        return Err("榜单页码无效".to_owned());
    }
    let page_size = page_size.clamp(1, super::models::MAX_RANKING_PAGE_SIZE);
    let client = client()?;
    match source {
        SourceId::Kuwo => kuwo_tracks(&client, board_id, page, page_size).await,
        SourceId::Kugou => kugou_tracks(&client, board_id, page, page_size).await,
        SourceId::Qq => qq_tracks(&client, board_id, page, page_size).await,
        SourceId::Netease => netease_tracks(&client, board_id, page, page_size).await,
        SourceId::Migu => migu_tracks(&client, board_id, page, page_size).await,
    }
}

pub async fn load_all_tracks(source: SourceId, board_id: &str) -> Result<RankingTrackList, String> {
    if !valid_board_id(board_id) {
        return Err("榜单编号无效".to_owned());
    }
    let client = client()?;
    let mut tracks = Vec::new();
    let mut page = 1;
    loop {
        let result = match source {
            SourceId::Kuwo => kuwo_tracks(&client, board_id, page, MAX_RANKING_PAGE_SIZE).await?,
            SourceId::Kugou => kugou_tracks(&client, board_id, page, MAX_RANKING_PAGE_SIZE).await?,
            SourceId::Qq => qq_tracks(&client, board_id, page, MAX_RANKING_PAGE_SIZE).await?,
            SourceId::Netease => {
                netease_tracks(&client, board_id, page, MAX_RANKING_PAGE_SIZE).await?
            }
            SourceId::Migu => migu_tracks(&client, board_id, page, MAX_RANKING_PAGE_SIZE).await?,
        };
        let reported_total = result.total;
        let next_page = result.next_page;
        let remaining = MAX_RANKING_TRACKS.saturating_sub(tracks.len() as u32) as usize;
        tracks.extend(result.tracks.into_iter().take(remaining));
        if tracks.len() as u32 >= MAX_RANKING_TRACKS || tracks.len() as u32 >= reported_total {
            break;
        }
        match next_page {
            Some(next_page) if next_page > page => page = next_page,
            _ => break,
        }
    }
    let total = tracks.len() as u32;
    Ok(RankingTrackList {
        source: source.as_id().to_owned(),
        board_id: board_id.to_owned(),
        tracks,
        total,
    })
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent("StrMusic/0.1")
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "无法创建榜单请求".to_owned())
}

async fn fetch_json(request: RequestBuilder, action: &str) -> Result<Value, String> {
    let response = request
        .send()
        .await
        .map_err(|error| format!("{action}失败：{}", error.without_url()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("{action}失败：HTTP {status}"));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(format!("{action}返回的数据超过大小限制"));
    }
    let mut response = response;
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("{action}数据传输中断：{}", error.without_url()))?
    {
        if chunk.len() > MAX_BODY_BYTES - body.len() {
            return Err(format!("{action}返回的数据超过大小限制"));
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| format!("{action}返回的数据无法解析"))
}

async fn kuwo_boards(client: &Client) -> Result<Vec<RankingBoard>, String> {
    let body = fetch_json(client.get(KUWO_BOARD_LIST_URL), "酷我榜单目录请求").await?;
    let mut boards = Vec::new();
    let mut seen = HashSet::new();
    collect_kuwo_boards(&body["child"], &mut seen, &mut boards);
    Ok(boards)
}

fn collect_kuwo_boards(value: &Value, seen: &mut HashSet<String>, boards: &mut Vec<RankingBoard>) {
    let Some(rows) = value.as_array() else {
        return;
    };
    for row in rows {
        let is_ranking = row["source"].as_str() == Some("1") || row["source"].as_u64() == Some(1);
        if is_ranking {
            let id = value_string(row, &["sourceid"]);
            if valid_board_id(&id) && seen.insert(id.clone()) {
                let info = value_string(row, &["info"]);
                let (description, update_note) = if info.starts_with("更新于") {
                    (String::new(), info)
                } else {
                    (info, String::new())
                };
                let name = value_string(row, &["name"]);
                if !name.is_empty() {
                    boards.push(RankingBoard {
                        id,
                        name,
                        description,
                        update_note,
                        track_count: 0,
                        play_count: parse_u64(&row["listen"]),
                        cover: cover_ref(row, &["pic"]),
                    });
                }
            }
        }
        collect_kuwo_boards(&row["child"], seen, boards);
    }
}

async fn kugou_boards(client: &Client) -> Result<Vec<RankingBoard>, String> {
    let body = fetch_json(
        client.get(KUGOU_BOARD_LIST_URL).query(&[
            ("version", "9108"),
            ("plat", "0"),
            ("showtype", "2"),
            ("parentid", "0"),
            ("apiver", "6"),
            ("area_code", "1"),
            ("withsong", "1"),
        ]),
        "酷狗榜单目录请求",
    )
    .await?;
    let rows = body["data"]["info"]
        .as_array()
        .ok_or_else(|| "酷狗音乐未返回榜单目录".to_owned())?;
    let mut seen = HashSet::new();
    Ok(rows
        .iter()
        .filter_map(|row| {
            if row["isvol"].as_u64() == Some(0) {
                return None;
            }
            let id = value_string(row, &["rankid"]);
            let name = value_string(row, &["rankname"]);
            if !valid_board_id(&id) || name.is_empty() || !seen.insert(id.clone()) {
                return None;
            }
            Some(RankingBoard {
                id,
                name,
                description: String::new(),
                update_note: String::new(),
                track_count: 0,
                play_count: parse_u64(&row["play_times"]),
                cover: cover_ref(row, &["img_9", "banner_9", "album_img_9"]),
            })
        })
        .collect())
}

async fn qq_boards(client: &Client) -> Result<Vec<RankingBoard>, String> {
    let body = fetch_json(client.get(QQ_BOARD_LIST_URL), "QQ 音乐榜单目录请求").await?;
    if body["code"].as_u64() != Some(0) {
        return Err("QQ 音乐未返回榜单目录".to_owned());
    }
    let rows = body["data"]["topList"]
        .as_array()
        .ok_or_else(|| "QQ 音乐未返回榜单目录".to_owned())?;
    let mut seen = HashSet::new();
    Ok(rows
        .iter()
        .filter_map(|row| {
            let id = value_string(row, &["id"]);
            if id == "201" || !valid_board_id(&id) || !seen.insert(id.clone()) {
                return None;
            }
            let name = qq_board_name(&value_string(row, &["topTitle"]));
            (!name.is_empty()).then(|| RankingBoard {
                id,
                name,
                description: String::new(),
                update_note: String::new(),
                track_count: 0,
                play_count: parse_u64(&row["listenCount"]),
                cover: cover_ref(row, &["picUrl"]),
            })
        })
        .collect())
}

async fn netease_boards(client: &Client) -> Result<Vec<RankingBoard>, String> {
    let body = fetch_json(client.get(NETEASE_BOARD_LIST_URL), "网易云榜单目录请求").await?;
    if body["code"].as_u64() != Some(200) {
        return Err("网易云音乐未返回榜单目录".to_owned());
    }
    let rows = body["list"]
        .as_array()
        .ok_or_else(|| "网易云音乐未返回榜单目录".to_owned())?;
    let mut seen = HashSet::new();
    Ok(rows
        .iter()
        .filter_map(|row| {
            let id = value_string(row, &["id"]);
            let name = value_string(row, &["name"]);
            if !valid_board_id(&id) || name.is_empty() || !seen.insert(id.clone()) {
                return None;
            }
            Some(RankingBoard {
                id,
                name,
                description: value_string(row, &["description"]),
                update_note: value_string(row, &["updateFrequency"]),
                track_count: value_u32(&row["trackCount"]),
                play_count: parse_u64(&row["playCount"]),
                cover: cover_ref(row, &["coverImgUrl"]),
            })
        })
        .collect())
}

async fn migu_boards(client: &Client) -> Result<Vec<RankingBoard>, String> {
    let body = fetch_json(
        client
            .get(MIGU_BOARD_LIST_URL)
            .header(REFERER, "https://app.c.nf.migu.cn/")
            .header("channel", "0146921"),
        "咪咕榜单目录请求",
    )
    .await?;
    if body["code"].as_str() != Some("000000") {
        return Err("咪咕音乐未返回榜单目录".to_owned());
    }
    let mut boards = Vec::new();
    let mut seen = HashSet::new();
    collect_migu_boards(&body["data"], &mut seen, &mut boards);
    Ok(boards)
}

fn collect_migu_boards(value: &Value, seen: &mut HashSet<String>, boards: &mut Vec<RankingBoard>) {
    match value {
        Value::Object(map) => {
            let id = value_string(value, &["rankId"]);
            let name = value_string(value, &["rankName"]);
            if valid_board_id(&id) && !name.is_empty() && seen.insert(id.clone()) {
                boards.push(RankingBoard {
                    id,
                    name,
                    description: value_string(value, &["description", "rankDesc"]),
                    update_note: value_string(value, &["updateNote", "updateFrequency"]),
                    track_count: value_u32(&value["trackCount"]),
                    play_count: None,
                    cover: cover_ref(value, &["imageUrl", "coverUrl"]),
                });
            }
            for child in map.values() {
                collect_migu_boards(child, seen, boards);
            }
        }
        Value::Array(rows) => {
            for child in rows {
                collect_migu_boards(child, seen, boards);
            }
        }
        _ => {}
    }
}

async fn kuwo_tracks(
    client: &Client,
    board_id: &str,
    page: u32,
    page_size: u32,
) -> Result<RankingTrackPage, String> {
    let body = fetch_json(
        client.get(KUWO_BOARD_DETAIL_URL).query(&[
            ("from", "pc"),
            ("fmt", "json"),
            ("pn", &page.saturating_sub(1).to_string()),
            ("rn", &page_size.to_string()),
            ("type", "bang"),
            ("data", "content"),
            ("id", board_id),
            ("show_copyright_off", "0"),
            ("pcmp4", "1"),
            ("isbang", "1"),
        ]),
        "酷我榜单曲目请求",
    )
    .await?;
    let rows = body["musiclist"]
        .as_array()
        .ok_or_else(|| "酷我榜单不存在或暂不可用".to_owned())?;
    let offset = (page - 1) * page_size;
    let tracks = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            ranked_track(
                offset + index as u32 + 1,
                value_string(row, &["id"]),
                value_string(row, &["name"]),
                value_string(row, &["artist"]),
                value_string(row, &["album"]),
                value_u32(&row["song_duration"]),
                None,
                None,
            )
        })
        .collect::<Vec<_>>();
    let total = parse_u32(&body["num"]).unwrap_or(offset + rows.len() as u32);
    Ok(track_page(
        SourceId::Kuwo,
        board_id,
        tracks,
        total,
        page,
        page_size,
    ))
}

async fn kugou_tracks(
    client: &Client,
    board_id: &str,
    page: u32,
    page_size: u32,
) -> Result<RankingTrackPage, String> {
    let body = fetch_json(
        client.get(KUGOU_BOARD_DETAIL_URL).query(&[
            ("version", "9108"),
            ("ranktype", "1"),
            ("plat", "0"),
            ("pagesize", &page_size.to_string()),
            ("area_code", "1"),
            ("page", &page.to_string()),
            ("rankid", board_id),
            ("with_res_tag", "0"),
            ("show_portrait_mv", "1"),
        ]),
        "酷狗榜单曲目请求",
    )
    .await?;
    if body["errcode"].as_u64() != Some(0) {
        return Err("酷狗榜单不存在或暂不可用".to_owned());
    }
    let rows = body["data"]["info"]
        .as_array()
        .ok_or_else(|| "酷狗榜单不存在或暂不可用".to_owned())?;
    let offset = (page - 1) * page_size;
    let tracks = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let filename = value_string(row, &["filename"]);
            let (fallback_artist, fallback_title) =
                filename.split_once(" - ").unwrap_or(("", &filename));
            let title = value_string(row, &["songname"]);
            let artist = kugou_artists(row);
            let hash = value_string(row, &["hash"]);
            let cover = cover_ref(row, &["album_sizable_cover"])
                .or_else(|| (!hash.is_empty()).then(|| CoverRef::Kugou { hash: hash.clone() }));
            ranked_track(
                offset + index as u32 + 1,
                value_string(row, &["audio_id", "album_audio_id", "hash"]),
                if title.is_empty() {
                    fallback_title.trim().to_owned()
                } else {
                    title
                },
                if artist.is_empty() {
                    fallback_artist.trim().to_owned()
                } else {
                    artist
                },
                value_string(row, &["remark"]),
                value_u32(&row["duration"]),
                cover,
                PlaybackMeta {
                    hash: (!hash.is_empty()).then_some(hash),
                    album_audio_id: Some(value_string(row, &["album_audio_id", "audio_id"])),
                    ..PlaybackMeta::default()
                }
                .into_option(),
            )
        })
        .collect::<Vec<_>>();
    let total = value_u32(&body["data"]["total"]).max(offset + rows.len() as u32);
    Ok(track_page(
        SourceId::Kugou,
        board_id,
        tracks,
        total,
        page,
        page_size,
    ))
}

async fn qq_tracks(
    client: &Client,
    board_id: &str,
    page: u32,
    page_size: u32,
) -> Result<RankingTrackPage, String> {
    let body = fetch_json(
        client.get(QQ_BOARD_DETAIL_URL).query(&[
            ("topid", board_id),
            ("format", "json"),
            ("page", "0"),
            ("num", "300"),
            ("song_begin", "0"),
        ]),
        "QQ 音乐榜单曲目请求",
    )
    .await?;
    if body["code"].as_u64() != Some(0) {
        return Err("QQ 音乐榜单不存在或暂不可用".to_owned());
    }
    let rows = body["songlist"]
        .as_array()
        .ok_or_else(|| "QQ 音乐榜单不存在或暂不可用".to_owned())?;
    let all_tracks = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let data = &row["data"];
            let album_mid = value_string(data, &["albummid"]);
            let singer_mid = value_string(&data["singer"][0], &["mid"]);
            let cover = [(album_mid.clone(), "T002"), (singer_mid, "T001")]
                .into_iter()
                .find(|(mid, _)| {
                    !mid.is_empty() && mid.bytes().all(|byte| byte.is_ascii_alphanumeric())
                })
                .map(|(mid, kind)| CoverRef::Image {
                    url: format!("https://y.gtimg.cn/music/photo_new/{kind}R150x150M000{mid}.jpg"),
                });
            ranked_track(
                value_u32(&row["cur_count"]).max(index as u32 + 1),
                value_string(data, &["songmid", "songid"]),
                value_string(data, &["songname"]),
                artist_names(&data["singer"]),
                value_string(data, &["albumname"]),
                value_u32(&data["interval"]),
                cover,
                PlaybackMeta {
                    song_id: Some(value_string(data, &["songid"])),
                    str_media_mid: Some(value_string(&data["file"], &["media_mid", "strMediaMid"])),
                    album_mid: (!album_mid.is_empty()).then_some(album_mid),
                    ..PlaybackMeta::default()
                }
                .into_option(),
            )
        })
        .collect::<Vec<_>>();
    let total = all_tracks.len() as u32;
    let tracks = page_slice(&all_tracks, page, page_size);
    Ok(track_page(
        SourceId::Qq,
        board_id,
        tracks,
        total,
        page,
        page_size,
    ))
}

async fn netease_tracks(
    client: &Client,
    board_id: &str,
    page: u32,
    page_size: u32,
) -> Result<RankingTrackPage, String> {
    let body = fetch_json(
        client
            .get(NETEASE_BOARD_DETAIL_URL)
            .query(&[("id", board_id)]),
        "网易云榜单曲目请求",
    )
    .await?;
    let result = &body["result"];
    let rows = result["tracks"]
        .as_array()
        .ok_or_else(|| "网易云榜单不存在、未公开或暂不可用".to_owned())?;
    let all_tracks = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let artists = if row["ar"].is_array() {
                &row["ar"]
            } else {
                &row["artists"]
            };
            let album = if row["al"].is_object() {
                &row["al"]
            } else {
                &row["album"]
            };
            let duration = value_u32(&row["dt"]).max(value_u32(&row["duration"])) / 1000;
            ranked_track(
                index as u32 + 1,
                value_string(row, &["id"]),
                value_string(row, &["name"]),
                artist_names(artists),
                value_string(album, &["name"]),
                duration,
                cover_ref(album, &["picUrl", "blurPicUrl"]),
                None,
            )
        })
        .collect::<Vec<_>>();
    let total = value_u32(&result["trackCount"]).max(all_tracks.len() as u32);
    let tracks = page_slice(&all_tracks, page, page_size);
    Ok(track_page(
        SourceId::Netease,
        board_id,
        tracks,
        total,
        page,
        page_size,
    ))
}

async fn migu_tracks(
    client: &Client,
    board_id: &str,
    page: u32,
    page_size: u32,
) -> Result<RankingTrackPage, String> {
    let body = fetch_json(
        client
            .get(MIGU_BOARD_DETAIL_URL)
            .query(&[("columnId", board_id), ("needAll", "0")])
            .header(REFERER, "https://app.c.nf.migu.cn/")
            .header("channel", "0146921"),
        "咪咕榜单曲目请求",
    )
    .await?;
    if body["code"].as_str() != Some("000000") {
        return Err("咪咕榜单不存在或暂不可用".to_owned());
    }
    let contents = body["columnInfo"]["contents"]
        .as_array()
        .ok_or_else(|| "咪咕榜单不存在或暂不可用".to_owned())?;
    let all_tracks = contents
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let song = &row["objectInfo"];
            let cover = song["albumImgs"]
                .as_array()
                .into_iter()
                .flatten()
                .find_map(|image| cover_ref(image, &["img"]));
            ranked_track(
                index as u32 + 1,
                value_string(song, &["songId", "copyrightId"]),
                value_string(song, &["songName"]),
                value_string(song, &["singer"]),
                value_string(song, &["album"]),
                parse_clock_duration(&value_string(song, &["length"])),
                cover,
                PlaybackMeta {
                    song_id: Some(value_string(song, &["songId"])),
                    copyright_id: Some(value_string(song, &["copyrightId"])),
                    ..PlaybackMeta::default()
                }
                .into_option(),
            )
        })
        .collect::<Vec<_>>();
    let total = value_u32(&body["columnInfo"]["contentsCount"]).max(all_tracks.len() as u32);
    let tracks = page_slice(&all_tracks, page, page_size);
    Ok(track_page(
        SourceId::Migu,
        board_id,
        tracks,
        total,
        page,
        page_size,
    ))
}

#[allow(clippy::too_many_arguments)]
fn ranked_track(
    rank: u32,
    id: String,
    title: String,
    artist: String,
    album: String,
    duration_seconds: u32,
    cover: Option<CoverRef>,
    playback: Option<PlaybackMeta>,
) -> Option<RankingTrack> {
    if id.is_empty() || title.is_empty() {
        return None;
    }
    Some(RankingTrack {
        rank,
        id,
        title,
        artist,
        album,
        duration_seconds,
        cover,
        playback,
    })
}

fn page_slice(tracks: &[RankingTrack], page: u32, page_size: u32) -> Vec<RankingTrack> {
    let start = ((page - 1) * page_size) as usize;
    tracks
        .iter()
        .skip(start)
        .take(page_size as usize)
        .cloned()
        .collect()
}

fn track_page(
    source: SourceId,
    board_id: &str,
    tracks: Vec<RankingTrack>,
    total: u32,
    page: u32,
    page_size: u32,
) -> RankingTrackPage {
    let total = total.min(MAX_RANKING_TRACKS);
    let total_pages = total.div_ceil(page_size).max(1);
    let next_page = (page < total_pages && !tracks.is_empty()).then_some(page + 1);
    RankingTrackPage {
        source: source.as_id().to_owned(),
        board_id: board_id.to_owned(),
        tracks,
        page,
        page_size,
        total,
        total_pages,
        next_page,
    }
}

fn kugou_artists(row: &Value) -> String {
    row["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|artist| value_string(artist, &["author_name"]))
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join("、")
}

fn cover_ref(value: &Value, keys: &[&str]) -> Option<CoverRef> {
    let url = value_string(value, keys);
    if url.is_empty() {
        return None;
    }
    CoverRef::image(url.replace("{size}", "240"))
}

fn parse_clock_duration(value: &str) -> u32 {
    let parts = value
        .split(':')
        .map(|part| part.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>();
    match parts.as_deref() {
        Some([minutes, seconds]) => minutes.saturating_mul(60).saturating_add(*seconds),
        Some([hours, minutes, seconds]) => hours
            .saturating_mul(3600)
            .saturating_add(minutes.saturating_mul(60))
            .saturating_add(*seconds),
        _ => 0,
    }
}

fn parse_u32(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
}

fn parse_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
}

fn qq_board_name(value: &str) -> String {
    let name = value.trim().strip_prefix("巅峰榜·").unwrap_or(value.trim());
    if name.is_empty() || name.ends_with('榜') {
        name.to_owned()
    } else {
        format!("{name}榜")
    }
}

fn valid_board_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_BOARD_ID_LENGTH
        && value.bytes().all(|byte| byte.is_ascii_digit())
}

const fn source_name(source: SourceId) -> &'static str {
    match source {
        SourceId::Kuwo => "酷我音乐",
        SourceId::Kugou => "酷狗音乐",
        SourceId::Qq => "QQ 音乐",
        SourceId::Netease => "网易云音乐",
        SourceId::Migu => "咪咕音乐",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_numeric_board_ids() {
        assert!(valid_board_id("19723756"));
        assert!(!valid_board_id(""));
        assert!(!valid_board_id("../93"));
        assert!(!valid_board_id("123456789012345678901"));
    }

    #[test]
    fn normalizes_qq_board_names() {
        assert_eq!(qq_board_name("巅峰榜·流行指数"), "流行指数榜");
        assert_eq!(qq_board_name("国乐榜"), "国乐榜");
        assert_eq!(qq_board_name(""), "");
    }

    #[test]
    fn parses_clock_durations() {
        assert_eq!(parse_clock_duration("03:09"), 189);
        assert_eq!(parse_clock_duration("01:03:09"), 3789);
        assert_eq!(parse_clock_duration(""), 0);
    }

    #[test]
    fn extracts_dynamic_kuwo_boards() {
        let value = json!({
            "child": [
                { "source": "5", "name": "排行榜", "child": [
                    { "source": "1", "sourceid": "93", "name": "飙升榜", "info": "更新于2026-11-26", "pic": "https://img1.kuwo.cn/board.png" },
                    { "source": "1", "sourceid": "16", "name": "热歌榜", "info": "热门歌曲", "pic": "" }
                ] }
            ]
        });
        let mut boards = Vec::new();
        let mut seen = HashSet::new();
        collect_kuwo_boards(&value["child"], &mut seen, &mut boards);
        assert_eq!(boards.len(), 2);
        assert_eq!(boards[0].id, "93");
        assert_eq!(boards[0].update_note, "更新于2026-11-26");
        assert_eq!(boards[1].description, "热门歌曲");
    }

    #[test]
    fn paginates_track_metadata() {
        let tracks = (1..=3)
            .map(|rank| RankingTrack {
                rank,
                id: rank.to_string(),
                title: format!("track-{rank}"),
                artist: String::new(),
                album: String::new(),
                duration_seconds: 0,
                cover: None,
                playback: None,
            })
            .collect::<Vec<_>>();
        let page = track_page(SourceId::Kuwo, "93", page_slice(&tracks, 2, 2), 3, 2, 2);
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].rank, 3);
        assert_eq!(page.total_pages, 2);
        assert_eq!(page.next_page, None);
    }

    #[test]
    fn caps_untrusted_track_totals() {
        let page = track_page(
            SourceId::Kuwo,
            "93",
            Vec::new(),
            MAX_RANKING_TRACKS + 1,
            1,
            MAX_RANKING_PAGE_SIZE,
        );
        assert_eq!(page.total, MAX_RANKING_TRACKS);
        assert_eq!(page.total_pages, MAX_RANKING_TRACKS / MAX_RANKING_PAGE_SIZE);
    }

    #[test]
    #[ignore = "requires live music platform ranking endpoints"]
    fn loads_all_live_ranking_sources() {
        for source in [
            SourceId::Kuwo,
            SourceId::Kugou,
            SourceId::Qq,
            SourceId::Netease,
            SourceId::Migu,
        ] {
            let catalog = tauri::async_runtime::block_on(load_boards(source))
                .unwrap_or_else(|error| panic!("{source:?} boards failed: {error}"));
            let mut loaded = None;
            let mut failures = Vec::new();
            for board in catalog.boards.iter().take(5) {
                match tauri::async_runtime::block_on(load_all_tracks(source, &board.id)) {
                    Ok(result) if !result.tracks.is_empty() => {
                        loaded = Some((board.name.clone(), result));
                        break;
                    }
                    Ok(_) => failures.push(format!("{}: empty", board.name)),
                    Err(error) => failures.push(format!("{}: {error}", board.name)),
                }
            }
            let (board_name, result) = loaded.unwrap_or_else(|| {
                panic!(
                    "{source:?} returned no ranking tracks: {}",
                    failures.join("; ")
                )
            });
            eprintln!(
                "{source:?}/{board_name}: tracks={} total={}",
                result.tracks.len(),
                result.total
            );
            assert_eq!(result.total as usize, result.tracks.len());
        }
    }
}
