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
        "QQ 音乐"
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
            return Err(SearchError::InvalidResponse("QQ 音乐搜索失败".to_owned()));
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
                let cover = [(album_mid, "T002"), (singer_mid, "T001")]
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
                })
            })
            .collect();
        Ok(SourceSearchResult { items, total })
    }
}
