use serde::{Deserialize, Serialize};
use serde_json::Value;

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
