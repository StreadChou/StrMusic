use super::{
    catalog,
    error::SearchError,
    lyrics::{self, LyricsRequest, TrackLyrics},
    models::{
        DEFAULT_PAGE_SIZE, DEFAULT_SEARCH_TYPE, DEFAULT_SOURCE, MAX_PAGE_SIZE, PlaylistCatalog,
        PlaylistCatalogRequest, RankingBoardsRequest, RankingCatalog, RankingTrackList,
        RankingTrackListRequest, RankingTrackPage, RankingTracksRequest, SearchRequest,
        SearchResponse, SourceId,
    },
    playlist::{self, PlaylistTrackList, TrackPage},
    ranking,
    service::SearchService,
};
use reqwest::Client;
use std::time::Duration;

pub struct MusicSourceGateway;

impl MusicSourceGateway {
    pub async fn search(request: SearchRequest) -> Result<SearchResponse, SearchError> {
        let query = request.query.trim();
        if query.is_empty() {
            return Err(SearchError::InvalidQuery);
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
            return Err(SearchError::InvalidSearchType);
        }
        let source = Self::source(request.source.as_deref())?;
        SearchService::new()?
            .search(query, page, page_size, source, search_type)
            .await
    }

    pub async fn discover_playlists(
        request: PlaylistCatalogRequest,
    ) -> Result<PlaylistCatalog, SearchError> {
        let source = Self::source(request.source.as_deref())?;
        let client = Client::builder()
            .user_agent("StrMusic/0.1")
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|error| SearchError::Network(error.to_string()))?;
        catalog::load(
            &client,
            source,
            request.sort.as_deref().filter(|value| !value.is_empty()),
            request.tag.as_deref().filter(|value| !value.is_empty()),
            request.page.unwrap_or(1),
            request.page_size.unwrap_or(24),
        )
        .await
        .map_err(SearchError::InvalidResponse)
    }

    pub async fn load_playlist_tracks(
        source: String,
        id: String,
        page: u32,
    ) -> Result<TrackPage, String> {
        let source_id = SourceId::parse(source.as_str())
            .ok_or_else(|| SearchError::UnsupportedSource(source.clone()).to_string())?;
        playlist::load_playlist_tracks(source_id, id, page).await
    }

    pub async fn load_all_playlist_tracks(
        source: String,
        id: String,
    ) -> Result<PlaylistTrackList, String> {
        let source_id = SourceId::parse(source.as_str())
            .ok_or_else(|| SearchError::UnsupportedSource(source.clone()).to_string())?;
        playlist::load_all_playlist_tracks(source_id, id).await
    }

    pub async fn load_search_cover(cover: super::models::CoverRef) -> Option<String> {
        super::cover::load_search_cover(cover).await
    }

    pub async fn load_track_cover(request: super::cover::TrackCoverRequest) -> Option<String> {
        super::cover::load_track_cover(request).await
    }

    pub async fn load_track_lyrics(request: LyricsRequest) -> Result<TrackLyrics, String> {
        lyrics::load(request).await
    }

    pub async fn list_ranking_boards(
        request: RankingBoardsRequest,
    ) -> Result<RankingCatalog, String> {
        let source = Self::source(request.source.as_deref()).map_err(|error| error.to_string())?;
        ranking::load_boards(source).await
    }

    pub async fn load_ranking_tracks(
        request: RankingTracksRequest,
    ) -> Result<RankingTrackPage, String> {
        let source = Self::source(request.source.as_deref()).map_err(|error| error.to_string())?;
        let page = request.page.unwrap_or(1);
        let page_size = request
            .page_size
            .unwrap_or(super::models::DEFAULT_RANKING_PAGE_SIZE);
        ranking::load_tracks(source, &request.board_id, page, page_size).await
    }

    pub async fn load_all_ranking_tracks(
        request: RankingTrackListRequest,
    ) -> Result<RankingTrackList, String> {
        let source = Self::source(request.source.as_deref()).map_err(|error| error.to_string())?;
        ranking::load_all_tracks(source, &request.board_id).await
    }

    fn source(value: Option<&str>) -> Result<SourceId, SearchError> {
        let value = value
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_SOURCE);
        SourceId::parse(value).ok_or_else(|| SearchError::UnsupportedSource(value.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_empty_source_to_default() {
        assert!(matches!(
            MusicSourceGateway::source(Some("")),
            Ok(SourceId::Kuwo)
        ));
        assert!(matches!(
            MusicSourceGateway::source(None),
            Ok(SourceId::Kuwo)
        ));
    }

    #[test]
    fn rejects_unsupported_source_in_gateway() {
        let error = MusicSourceGateway::source(Some("unsupported"))
            .expect_err("unsupported source should be rejected");
        assert_eq!(error.to_string(), "音乐来源不受支持: unsupported");
    }
}
