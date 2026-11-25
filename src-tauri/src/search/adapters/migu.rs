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
use serde_json::Value;
use std::collections::HashSet;

const SEARCH_URL: &str = "https://app.c.nf.migu.cn/MIGUM2.0/v1.0/content/search_all.do";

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
        "咪咕音乐"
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
            return Err(SearchError::InvalidResponse("咪咕音乐搜索失败".to_owned()));
        }
        if body["songResultData"].is_null() {
            return Ok(SourceSearchResult {
                items: Vec::new(),
                total: 0,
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
                })
            })
            .collect();
        Ok(SourceSearchResult { items, total })
    }
}
