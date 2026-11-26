use super::{
    adapters::{MusicSourceAdapter, create_adapters},
    error::SearchError,
    models::{SearchResponse, SourceId},
};
use reqwest::Client;
use std::{sync::Arc, time::Duration};

pub struct SearchService {
    sources: Vec<Arc<dyn MusicSourceAdapter>>,
}
impl SearchService {
    pub fn new() -> Result<Self, SearchError> {
        let client = Client::builder()
            .user_agent("StrMusic/0.1")
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| SearchError::Network(error.to_string()))?;
        Ok(Self {
            sources: create_adapters(client),
        })
    }
    pub async fn search(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
        source_id: SourceId,
        search_type: &str,
    ) -> Result<SearchResponse, SearchError> {
        let source = self
            .sources
            .iter()
            .find(|source| source_id.as_id() == source.id())
            .ok_or_else(|| SearchError::InvalidResponse("未找到指定的音乐来源".to_string()))?;
        let result = source
            .search_typed(query, page, page_size, search_type)
            .await?;
        Ok(SearchResponse {
            query: query.to_string(),
            page,
            page_size,
            total: result.total,
            total_pages: result.total.div_ceil(page_size).max(1),
            items: result.items,
            playlists: result.playlists,
        })
    }
}
