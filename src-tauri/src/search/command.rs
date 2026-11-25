use super::{
    error::SearchError,
    models::{DEFAULT_PAGE_SIZE, DEFAULT_SOURCE, MAX_PAGE_SIZE, SearchRequest, SearchResponse},
    service::SearchService,
};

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
    let service = SearchService::new().map_err(|error| error.to_string())?;
    service
        .search(
            query,
            page,
            page_size,
            request.source.as_deref().unwrap_or(DEFAULT_SOURCE),
        )
        .await
        .map_err(|error| error.to_string())
}
