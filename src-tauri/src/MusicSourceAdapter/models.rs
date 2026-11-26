use serde::{Deserialize, Serialize};
use std::fmt;

pub const DEFAULT_PAGE_SIZE: u32 = 20;
pub const MAX_PAGE_SIZE: u32 = 50;
pub const DEFAULT_RANKING_PAGE_SIZE: u32 = 60;
pub const MAX_RANKING_PAGE_SIZE: u32 = 100;
pub const MAX_RANKING_TRACKS: u32 = 1000;
pub const DEFAULT_SOURCE: &str = "kw";
pub const DEFAULT_SEARCH_TYPE: &str = "music";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceId {
    Kuwo,
    Kugou,
    Qq,
    Netease,
    Migu,
}

impl SourceId {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "kw" => Some(Self::Kuwo),
            "kg" => Some(Self::Kugou),
            "tx" => Some(Self::Qq),
            "wy" => Some(Self::Netease),
            "mg" => Some(Self::Migu),
            _ => None,
        }
    }

    pub const fn as_id(self) -> &'static str {
        match self {
            Self::Kuwo => "kw",
            Self::Kugou => "kg",
            Self::Qq => "tx",
            Self::Netease => "wy",
            Self::Migu => "mg",
        }
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_id())
    }
}

#[derive(Debug, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub source: Option<String>,
    pub search_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PlaylistCatalogRequest {
    pub source: Option<String>,
    pub sort: Option<String>,
    pub tag: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct RankingBoardsRequest {
    pub source: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RankingTracksRequest {
    pub source: Option<String>,
    pub board_id: String,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct RankingTrackListRequest {
    pub source: Option<String>,
    pub board_id: String,
}

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub query: String,
    pub page: u32,
    pub page_size: u32,
    pub total: u32,
    pub total_pages: u32,
    pub items: Vec<MusicItem>,
    pub playlists: Vec<PlaylistItem>,
}

#[derive(Debug, Serialize, Clone)]
pub struct MusicItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_seconds: u32,
    pub source: String,
    pub source_name: String,
    pub cover: Option<CoverRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playback: Option<PlaybackMeta>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PlaylistItem {
    pub id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub song_count: u32,
    pub source: String,
    pub source_name: String,
    pub cover: Option<CoverRef>,
    pub play_count: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PlaylistTag {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct PlaylistTagGroup {
    pub name: String,
    pub tags: Vec<PlaylistTag>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PlaylistSort {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct PlaylistCatalog {
    pub source: String,
    pub source_name: String,
    pub sorts: Vec<PlaylistSort>,
    pub tag_groups: Vec<PlaylistTagGroup>,
    pub hot_tags: Vec<PlaylistTag>,
    pub items: Vec<PlaylistItem>,
    pub page: u32,
    pub page_size: u32,
    pub total: u32,
    pub total_pages: u32,
}

#[derive(Debug, Serialize, Clone)]
pub struct RankingBoard {
    pub id: String,
    pub name: String,
    pub description: String,
    pub update_note: String,
    pub track_count: u32,
    pub play_count: Option<u64>,
    pub cover: Option<CoverRef>,
}

#[derive(Debug, Serialize)]
pub struct RankingCatalog {
    pub source: String,
    pub source_name: String,
    pub boards: Vec<RankingBoard>,
}

#[derive(Debug, Serialize, Clone)]
pub struct RankingTrack {
    pub rank: u32,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_seconds: u32,
    pub cover: Option<CoverRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playback: Option<PlaybackMeta>,
}

#[derive(Debug, Serialize)]
pub struct RankingTrackPage {
    pub source: String,
    pub board_id: String,
    pub tracks: Vec<RankingTrack>,
    pub page: u32,
    pub page_size: u32,
    pub total: u32,
    pub total_pages: u32,
    pub next_page: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct RankingTrackList {
    pub source: String,
    pub board_id: String,
    pub tracks: Vec<RankingTrack>,
    pub total: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoverRef {
    Image { url: String },
    Kugou { hash: String },
}

impl CoverRef {
    pub fn image(url: String) -> Option<Self> {
        (!url.is_empty()).then_some(Self::Image { url })
    }
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
pub struct PlaybackMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_audio_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copyright_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub str_media_mid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_mid: Option<String>,
}

impl PlaybackMeta {
    pub fn into_option(self) -> Option<Self> {
        (self.hash.is_some()
            || self.album_audio_id.is_some()
            || self.song_id.is_some()
            || self.copyright_id.is_some()
            || self.str_media_mid.is_some()
            || self.album_mid.is_some())
        .then_some(self)
    }
}
