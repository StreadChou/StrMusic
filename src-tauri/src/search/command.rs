use super::{
    adapters::catalog,
    error::SearchError,
    models::{
        DEFAULT_PAGE_SIZE, DEFAULT_SEARCH_TYPE, DEFAULT_SOURCE, MAX_PAGE_SIZE, SearchRequest,
        SearchResponse,
    },
    service::SearchService,
};
use reqwest::Client;
use std::time::Duration;

#[tauri::command]
pub async fn search_music(request: SearchRequest) -> Result<SearchResponse, String> {
    let query = request.query.trim();
    if query.is_empty() {
        return Err(SearchError::InvalidQuery.to_string());
    }
    let page = request.page.unwrap_or(1).max(1);
    let page_size = request
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let search_type = request
        .search_type
        .as_deref()
        .unwrap_or(DEFAULT_SEARCH_TYPE);
    if !matches!(search_type, "music" | "playlist") {
        return Err("搜索类型不受支持".to_string());
    }
    let service = SearchService::new().map_err(|error| error.to_string())?;
    service
        .search(
            query,
            page,
            page_size,
            request.source.as_deref().unwrap_or(DEFAULT_SOURCE),
            search_type,
        )
        .await
        .map_err(|error| error.to_string())
}

#[derive(Debug, serde::Deserialize)]
pub struct PlaylistCatalogRequest {
    pub source: Option<String>,
    pub sort: Option<String>,
    pub tag: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[tauri::command]
pub async fn discover_playlists(
    request: PlaylistCatalogRequest,
) -> Result<super::models::PlaylistCatalog, String> {
    let source = request.source.as_deref().unwrap_or(DEFAULT_SOURCE);
    eprintln!(
        "discover_playlists source={source} sort={:?} tag={:?} page={:?}",
        request.sort, request.tag, request.page
    );
    if !matches!(source, "kw" | "kg" | "tx" | "wy" | "mg") {
        return Err("歌单平台不受支持".to_owned());
    }
    let client = Client::builder()
        .user_agent("StrMusic/0.1")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|error| format!("无法创建歌单请求：{error}"))?;
    let result = catalog::load(
        &client,
        source,
        request.sort.as_deref().filter(|value| !value.is_empty()),
        request.tag.as_deref().filter(|value| !value.is_empty()),
        request.page.unwrap_or(1),
        request.page_size.unwrap_or(24),
    )
    .await;
    match &result {
        Ok(catalog) => eprintln!(
            "discover_playlists loaded source={} items={} tags={} groups={}",
            catalog.source,
            catalog.items.len(),
            catalog.hot_tags.len(),
            catalog.tag_groups.len()
        ),
        Err(error) => eprintln!("discover_playlists failed: {error}"),
    }
    result
}
