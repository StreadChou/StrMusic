use super::{
    gateway::MusicSourceGateway,
    lyrics::{LyricsRequest, TrackLyrics},
    models::{
        PlaylistCatalog, PlaylistCatalogRequest, RankingBoardsRequest, RankingCatalog,
        RankingTrackList, RankingTrackListRequest, RankingTrackPage, RankingTracksRequest,
        SearchRequest, SearchResponse,
    },
    playlist::{PlaylistTrackList, TrackPage},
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
pub async fn load_all_playlist_tracks(
    source: String,
    id: String,
) -> Result<PlaylistTrackList, String> {
    MusicSourceGateway::load_all_playlist_tracks(source, id).await
}

#[tauri::command]
pub async fn load_search_cover(cover: super::models::CoverRef) -> Option<String> {
    MusicSourceGateway::load_search_cover(cover).await
}

#[tauri::command]
pub async fn load_track_cover(request: super::cover::TrackCoverRequest) -> Option<String> {
    MusicSourceGateway::load_track_cover(request).await
}

#[tauri::command]
pub async fn load_track_lyrics(request: LyricsRequest) -> Result<TrackLyrics, String> {
    MusicSourceGateway::load_track_lyrics(request).await
}

#[tauri::command]
pub async fn list_ranking_boards(request: RankingBoardsRequest) -> Result<RankingCatalog, String> {
    MusicSourceGateway::list_ranking_boards(request).await
}

#[tauri::command]
pub async fn load_ranking_tracks(
    request: RankingTracksRequest,
) -> Result<RankingTrackPage, String> {
    MusicSourceGateway::load_ranking_tracks(request).await
}

#[tauri::command]
pub async fn load_all_ranking_tracks(
    request: RankingTrackListRequest,
) -> Result<RankingTrackList, String> {
    MusicSourceGateway::load_all_ranking_tracks(request).await
}
