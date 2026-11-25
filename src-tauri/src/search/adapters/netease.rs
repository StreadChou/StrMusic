use super::{
    MusicSourceAdapter, SourceSearchResult,
    base::{SourceAdapterBase, artist_names, search_rows, value_string, value_u32},
};
use crate::search::{
    error::SearchError,
    models::{CoverRef, MusicItem},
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
                })
            })
            .collect();
        Ok(SourceSearchResult { items, total })
    }
}
