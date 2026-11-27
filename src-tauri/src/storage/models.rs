use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub locale: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            locale: crate::locale::DEFAULT_LOCALE.to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAppSettingsRequest {
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MusicSourceOrigin {
    Url,
    File,
}

impl MusicSourceOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::File => "file",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicSource {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub homepage: String,
    pub origin: MusicSourceOrigin,
    pub source_url: Option<String>,
    pub file_name: Option<String>,
    pub script_bytes: u64,
    pub enabled: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMusicSourceFileRequest {
    pub content: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMusicSourceUrlRequest {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMusicSourceRequest {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub homepage: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetMusicSourceEnabledRequest {
    pub id: i64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteMusicSourceRequest {
    pub id: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReorderMusicSourcesRequest {
    pub ids: Vec<i64>,
}

#[derive(Debug, Clone)]
pub(crate) struct MusicSourceRuntimeRef {
    pub id: i64,
    pub name: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub(crate) struct MusicSourceRuntimeConfig {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub homepage: String,
    pub updated_at: i64,
    pub script: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoritePlaylist {
    pub id: i64,
    pub provider_id: String,
    pub remote_id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub song_count: u32,
    #[serde(default)]
    pub cover: Option<Value>,
    pub favorited_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFavoritePlaylistRequest {
    pub provider_id: String,
    pub remote_id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub song_count: u32,
    pub cover: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveFavoritePlaylistRequest {
    pub provider_id: String,
    pub remote_id: String,
}
