use super::{
    MusicSourceAdapter, SourceSearchResult,
    base::{SourceAdapterBase, value_string, value_u32},
};
use crate::search::{
    error::SearchError,
    models::{CoverRef, MusicItem},
};
use async_trait::async_trait;
use reqwest::Client;

pub struct KugouAdapter {
    base: SourceAdapterBase,
}
impl KugouAdapter {
    pub fn new(client: Client) -> Self {
        Self {
            base: SourceAdapterBase::new(client),
        }
    }
}

#[async_trait]
impl MusicSourceAdapter for KugouAdapter {
    fn id(&self) -> &'static str {
        "kg"
    }
    fn name(&self) -> &'static str {
        "酷狗音乐"
    }
    async fn search(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
    ) -> Result<SourceSearchResult, SearchError> {
        let url = format!(
            "https://songsearch.kugou.com/song_search_v2?platform=AndroidFilter&iscorrection=1&keyword={}&hifiquality=0&pagesize={}&PrivilegeFilter=0&page={}",
            urlencoding::encode(query),
            page_size,
            page
        );
        let body = self.base.get_json(&url).await?;
        if body["error_code"].as_u64() != Some(0) {
            return Err(SearchError::InvalidResponse("酷狗搜索失败".to_string()));
        }
        let data = &body["data"];
        let total = value_u32(&data["total"]);
        if data["total"].as_u64() == Some(0) || (total > 0 && page > total.div_ceil(page_size)) {
            return Ok(SourceSearchResult {
                items: Vec::new(),
                total,
            });
        }
        let list = data["lists"]
            .as_array()
            .ok_or_else(|| SearchError::InvalidResponse("缺少酷狗歌曲列表".to_string()))?;
        let items = list
            .iter()
            .filter_map(|item| {
                let id = value_string(item, &["Audioid", "MixSongID"]);
                let title = value_string(item, &["OriSongName", "SongName"]);
                if id.is_empty() || title.is_empty() {
                    return None;
                }
                let hash = value_string(item, &["FileHash"]);
                let cover =
                    CoverRef::image(value_string(item, &["AlbumImage"]).replace("{size}", "150"))
                        .or_else(|| (!hash.is_empty()).then_some(CoverRef::Kugou { hash }));
                Some(MusicItem {
                    id,
                    title,
                    artist: value_string(item, &["SingerName"]),
                    album: value_string(item, &["AlbumName"]),
                    duration_seconds: value_u32(&item["Duration"]),
                    source: self.id().to_string(),
                    source_name: self.name().to_string(),
                    cover,
                })
            })
            .collect();
        Ok(SourceSearchResult { items, total })
    }
}
