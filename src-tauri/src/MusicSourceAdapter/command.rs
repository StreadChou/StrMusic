use super::{
    gateway::MusicSourceGateway,
    models::{PlaylistCatalog, PlaylistCatalogRequest, SearchRequest, SearchResponse},
    playlist::TrackPage,
};

#[tauri::command]
pub async fn search_music(request: SearchRequest) -> Result<SearchResponse, String> {
    MusicSourceGateway::search(request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn discover_playlists(
    request: PlaylistCatalogRequest,
) -> Result<PlaylistCatalog, String> {
    MusicSourceGateway::discover_playlists(request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn load_playlist_tracks(
    source: String,
    id: String,
    page: u32,
) -> Result<TrackPage, String> {
    MusicSourceGateway::load_playlist_tracks(source, id, page).await
}

#[tauri::command]
pub async fn load_search_cover(cover: super::models::CoverRef) -> Option<String> {
    MusicSourceGateway::load_search_cover(cover).await
}
