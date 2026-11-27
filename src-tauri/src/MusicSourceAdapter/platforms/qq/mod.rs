use crate::MusicSourceAdapter::{
    adapters::{MusicSourceAdapter, SourceSearchResult},
    base::{SourceAdapterBase, artist_names, search_rows, value_string, value_u32},
};
use crate::MusicSourceAdapter::{
    error::SearchError,
    models::{CoverRef, MusicItem, PlaybackMeta, PlaylistItem},
};
use async_trait::async_trait;
use reqwest::Client;

const SEARCH_URL: &str = "https://c.y.qq.com/soso/fcgi-bin/client_search_cp";

pub struct QqAdapter {
    base: SourceAdapterBase,
}

impl QqAdapter {
    pub fn new(client: Client) -> Self {
        Self {
            base: SourceAdapterBase::new(client),
        }
    }
}

#[async_trait]
impl MusicSourceAdapter for QqAdapter {
    fn id(&self) -> &'static str {
        "tx"
    }

    fn name(&self) -> &'static str {
        crate::platform_names::default_display_name(self.id()).unwrap_or("在线音乐")
    }

    async fn search(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
    ) -> Result<SourceSearchResult, SearchError> {
        let body = self
            .base
            .get_json_with_query(
                SEARCH_URL,
                &[
                    ("w", query),
                    ("p", &page.to_string()),
                    ("n", &page_size.to_string()),
                    ("format", "json"),
                    ("new_json", "1"),
                ],
            )
            .await?;
        if body["code"].as_u64() != Some(0) {
            return Err(SearchError::InvalidResponse("搜索失败".to_owned()));
        }
        let (total, rows) = search_rows(&body["data"]["song"], "totalnum", "list")?;
        let items = rows
            .iter()
            .filter_map(|row| {
                let id = value_string(row, &["mid", "id"]);
                let title = value_string(row, &["title", "name"]);
                if id.is_empty() || title.is_empty() {
                    return None;
                }
                let album_mid = value_string(&row["album"], &["mid"]);
                let singer_mid = value_string(&row["singer"][0], &["mid"]);
                let cover = [(album_mid.clone(), "T002"), (singer_mid, "T001")]
                    .into_iter()
                    .find(|(mid, _)| {
                        !mid.is_empty() && mid.bytes().all(|byte| byte.is_ascii_alphanumeric())
                    })
                    .and_then(|(mid, kind)| {
                        CoverRef::image(format!(
                            "https://y.gtimg.cn/music/photo_new/{kind}R150x150M000{mid}.jpg"
                        ))
                    });
                Some(MusicItem {
                    id,
                    title,
                    artist: artist_names(&row["singer"]),
                    album: value_string(&row["album"], &["name"]),
                    duration_seconds: value_u32(&row["interval"]),
                    source: self.id().to_owned(),
                    source_name: self.name().to_owned(),
                    cover,
                    playback: PlaybackMeta {
                        song_id: Some(value_string(row, &["id"])),
                        str_media_mid: Some(value_string(&row["file"], &["media_mid"])),
                        album_mid: (!album_mid.is_empty()).then_some(album_mid),
                        ..PlaybackMeta::default()
                    }
                    .into_option(),
                })
            })
            .collect();
        Ok(SourceSearchResult {
            items,
            total,
            playlists: Vec::new(),
        })
    }

    async fn search_typed(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
        search_type: &str,
    ) -> Result<SourceSearchResult, SearchError> {
        if search_type == "music" {
            return self.search(query, page, page_size).await;
        }
        let body = self
            .base
            .get_json_with_referer(
                "https://c.y.qq.com/soso/fcgi-bin/client_music_search_songlist",
                &[
                    ("query", query),
                    ("page_no", &(page - 1).to_string()),
                    ("num_per_page", &page_size.to_string()),
                    ("format", "json"),
                    ("remoteplace", "txt.yqq.playlist"),
                    ("inCharset", "utf8"),
                    ("outCharset", "utf-8"),
                ],
                "https://y.qq.com/portal/search.html",
            )
            .await?;
        if body["code"].as_u64() != Some(0) {
            return Err(SearchError::InvalidResponse("歌单搜索失败".to_owned()));
        }
        let data = &body["data"];
        let total = value_u32(&data["sum"]);
        let playlists = data["list"].as_array().map_or_else(Vec::new, |list| {
            list.iter()
                .filter_map(|item| {
                    let id = value_string(item, &["dissid"]);
                    let title = value_string(item, &["dissname"]);
                    (!id.is_empty() && !title.is_empty()).then(|| PlaylistItem {
                        id,
                        title,
                        author: value_string(&item["creator"], &["name"]),
                        description: value_string(item, &["introduction"]),
                        song_count: value_u32(&item["song_count"]),
                        source: self.id().to_owned(),
                        source_name: self.name().to_owned(),
                        cover: CoverRef::image(value_string(item, &["imgurl"])),
                        play_count: Some(value_string(item, &["listennum"])),
                    })
                })
                .collect()
        });
        Ok(SourceSearchResult {
            items: Vec::new(),
            total,
            playlists,
        })
    }
}
