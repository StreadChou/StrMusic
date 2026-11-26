use crate::MusicSourceAdapter::{
    adapters::{MusicSourceAdapter, SourceSearchResult},
    base::{SourceAdapterBase, artist_names, search_rows, value_string, value_u32},
};
use crate::MusicSourceAdapter::{
    error::SearchError,
    models::{CoverRef, MusicItem, PlaylistItem},
};
use async_trait::async_trait;
use reqwest::Client;

const SEARCH_URL: &str = "https://music.163.com/api/cloudsearch/pc";

pub struct NeteaseAdapter {
    base: SourceAdapterBase,
}

impl NeteaseAdapter {
    pub fn new(client: Client) -> Self {
        Self {
            base: SourceAdapterBase::new(client),
        }
    }
}

#[async_trait]
impl MusicSourceAdapter for NeteaseAdapter {
    fn id(&self) -> &'static str {
        "wy"
    }

    fn name(&self) -> &'static str {
        "网易云音乐"
    }

    async fn search(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
    ) -> Result<SourceSearchResult, SearchError> {
        let offset = u64::from(page - 1) * u64::from(page_size);
        let body = self
            .base
            .get_json_with_query(
                SEARCH_URL,
                &[
                    ("s", query),
                    ("type", "1"),
                    ("offset", &offset.to_string()),
                    ("limit", &page_size.to_string()),
                ],
            )
            .await?;
        if body["code"].as_u64() != Some(200) {
            return Err(SearchError::InvalidResponse(
                "网易云音乐搜索失败".to_owned(),
            ));
        }
        let (total, rows) = search_rows(&body["result"], "songCount", "songs")?;
        let items = rows
            .iter()
            .filter_map(|row| {
                let id = value_string(row, &["id"]);
                let title = value_string(row, &["name"]);
                if id.is_empty() || title.is_empty() {
                    return None;
                }
                Some(MusicItem {
                    id,
                    title,
                    artist: artist_names(&row["ar"]),
                    album: value_string(&row["al"], &["name"]),
                    duration_seconds: value_u32(&row["dt"]) / 1000,
                    source: self.id().to_owned(),
                    source_name: self.name().to_owned(),
                    cover: CoverRef::image(value_string(&row["al"], &["picUrl"])),
                    playback: None,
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
        let offset = u64::from(page - 1) * u64::from(page_size);
        let body = self
            .base
            .get_json_with_query(
                SEARCH_URL,
                &[
                    ("s", query),
                    ("type", "1000"),
                    ("offset", &offset.to_string()),
                    ("limit", &page_size.to_string()),
                ],
            )
            .await?;
        if body["code"].as_u64() != Some(200) {
            return Err(SearchError::InvalidResponse(
                "网易云音乐歌单搜索失败".to_owned(),
            ));
        }
        let result = &body["result"];
        let total = value_u32(&result["playlistCount"]);
        let playlists = result["playlists"]
            .as_array()
            .map_or_else(Vec::new, |list| {
                list.iter()
                    .filter_map(|item| {
                        let id = value_string(item, &["id"]);
                        let title = value_string(item, &["name"]);
                        (!id.is_empty() && !title.is_empty()).then(|| PlaylistItem {
                            id,
                            title,
                            author: value_string(&item["creator"], &["nickname"]),
                            description: value_string(item, &["description"]),
                            song_count: value_u32(&item["trackCount"]),
                            source: self.id().to_owned(),
                            source_name: self.name().to_owned(),
                            cover: CoverRef::image(value_string(item, &["coverImgUrl"])),
                            play_count: Some(value_string(item, &["playCount"])),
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
