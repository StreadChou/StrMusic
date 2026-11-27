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
use serde_json::Value;
use std::collections::HashSet;

const SEARCH_URL: &str = "https://app.c.nf.migu.cn/MIGUM2.0/v1.0/content/search_all.do";
const PLAYLIST_API_PAGE_SIZE: u64 = 20;

pub struct MiguAdapter {
    base: SourceAdapterBase,
}

impl MiguAdapter {
    pub fn new(client: Client) -> Self {
        Self {
            base: SourceAdapterBase::new(client),
        }
    }
}

#[async_trait]
impl MusicSourceAdapter for MiguAdapter {
    fn id(&self) -> &'static str {
        "mg"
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
                    ("text", query),
                    ("pageNo", &page.to_string()),
                    ("pageSize", &page_size.to_string()),
                    ("searchSwitch", r#"{"song":1}"#),
                    ("isCopyright", "1"),
                    ("isCorrect", "1"),
                    ("sort", "0"),
                ],
            )
            .await?;
        if body["code"].as_str() != Some("000000") {
            return Err(SearchError::InvalidResponse("搜索失败".to_owned()));
        }
        if body["songResultData"].is_null() {
            return Ok(SourceSearchResult {
                items: Vec::new(),
                total: 0,
                playlists: Vec::new(),
            });
        }
        let (total, groups) = search_rows(&body["songResultData"], "totalCount", "resultList")?;
        let mut seen = HashSet::new();
        let items = groups
            .iter()
            .flat_map(|group| {
                group
                    .as_array()
                    .map_or_else(|| std::slice::from_ref(group), Vec::as_slice)
            })
            .filter_map(|row| {
                let id = value_string(row, &["copyrightId", "id", "songId"]);
                let title = value_string(row, &["name"]);
                if id.is_empty() || title.is_empty() || !seen.insert(id.clone()) {
                    return None;
                }
                let album = row["albums"]
                    .as_array()
                    .and_then(|albums| albums.first())
                    .map(|album: &Value| value_string(album, &["name"]))
                    .unwrap_or_default();
                let cover = row["imgItems"].as_array().and_then(|images| {
                    images
                        .iter()
                        .filter_map(|image| CoverRef::image(value_string(image, &["img"])))
                        .next()
                });
                Some(MusicItem {
                    id,
                    title,
                    artist: artist_names(&row["singers"]),
                    album,
                    duration_seconds: value_u32(&row["duration"]),
                    source: self.id().to_owned(),
                    source_name: self.name().to_owned(),
                    cover,
                    playback: PlaybackMeta {
                        song_id: Some(value_string(row, &["songId"])),
                        copyright_id: Some(value_string(row, &["copyrightId"])),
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
        let start = u64::from(page - 1) * u64::from(page_size);
        let end = start + u64::from(page_size);
        let mut playlists = Vec::new();
        let mut total = 0;
        for index in start / PLAYLIST_API_PAGE_SIZE..end.div_ceil(PLAYLIST_API_PAGE_SIZE) {
            let (count, rows) = self.playlist_page(query, index + 1).await?;
            total = count;
            let base = index * PLAYLIST_API_PAGE_SIZE;
            playlists.extend(
                rows.into_iter()
                    .skip(start.saturating_sub(base) as usize)
                    .take((end.min(u64::from(total)).saturating_sub(start.max(base))) as usize),
            );
            if base + PLAYLIST_API_PAGE_SIZE >= u64::from(total) {
                break;
            }
        }
        Ok(SourceSearchResult {
            items: Vec::new(),
            total,
            playlists,
        })
    }
}

impl MiguAdapter {
    async fn playlist_page(
        &self,
        query: &str,
        page: u64,
    ) -> Result<(u32, Vec<PlaylistItem>), SearchError> {
        let body = self
            .base
            .get_json_with_query(
                SEARCH_URL,
                &[
                    ("isCorrect", "1"),
                    ("isCopyright", "1"),
                    ("searchSwitch", r#"{"songlist":1}"#),
                    ("pageSize", &PLAYLIST_API_PAGE_SIZE.to_string()),
                    ("text", query),
                    ("pageNo", &page.to_string()),
                    ("sort", "0"),
                ],
            )
            .await?;
        if body["code"].as_str() != Some("000000") {
            return Err(SearchError::InvalidResponse("歌单搜索失败".to_owned()));
        }
        let data = &body["songListResultData"];
        if data.is_null() {
            return Ok((0, Vec::new()));
        }
        let (total, rows) = search_rows(data, "totalCount", "result")?;
        let playlists = rows
            .iter()
            .filter_map(|item| {
                let id = value_string(item, &["id"]);
                let title = value_string(item, &["name"]);
                (!id.is_empty() && !title.is_empty()).then(|| PlaylistItem {
                    id,
                    title,
                    author: value_string(item, &["userName"]),
                    description: String::new(),
                    song_count: value_u32(&item["musicNum"]),
                    source: self.id().to_owned(),
                    source_name: self.name().to_owned(),
                    cover: CoverRef::image(value_string(item, &["musicListPicUrl"])),
                    play_count: Some(value_string(item, &["playNum"])),
                })
            })
            .collect();
        Ok((total, playlists))
    }
}
