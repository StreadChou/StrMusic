use serde::{Deserialize, Serialize};

pub const DEFAULT_PAGE_SIZE: u32 = 20;
pub const MAX_PAGE_SIZE: u32 = 50;
pub const DEFAULT_SOURCE: &str = "kw";
pub const DEFAULT_SEARCH_TYPE: &str = "music";

#[derive(Debug, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub source: Option<String>,
    pub search_type: Option<String>,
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
