use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use crate::playback_quality::DEFAULT_QUALITY_PRIORITY;

const DEFAULT_MEDIA_DEVICE_ID: &str = "default";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub sync_settings: bool,
    pub locale: String,
    pub platform_names: BTreeMap<String, String>,
    pub window_control_style: Option<WindowControlStyle>,
    pub lyrics: LyricSettings,
    pub playback: PlaybackSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            sync_settings: true,
            locale: crate::locale::DEFAULT_LOCALE.to_owned(),
            platform_names: crate::platform_names::default_display_names(),
            window_control_style: None,
            lyrics: LyricSettings::default(),
            playback: PlaybackSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAppSettingsRequest {
    pub sync_settings: Option<bool>,
    pub locale: Option<String>,
    pub platform_names: Option<BTreeMap<String, String>>,
    pub window_control_style: Option<WindowControlStyle>,
    pub lyrics: Option<LyricSettings>,
    pub playback: Option<PlaybackSettings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowControlStyle {
    Windows,
    Macos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LyricSettings {
    pub show_translation: bool,
    pub show_romanization: bool,
    pub swap_translation_and_romanization: bool,
    pub karaoke: bool,
    pub playback_traditional: bool,
    pub download_traditional: bool,
    pub status_bar: bool,
}

impl Default for LyricSettings {
    fn default() -> Self {
        Self {
            show_translation: true,
            show_romanization: false,
            swap_translation_and_romanization: false,
            karaoke: false,
            playback_traditional: false,
            download_traditional: false,
            status_bar: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaybackSettings {
    pub power_save_blocker: bool,
    pub max_output_channel_count: bool,
    pub pause_on_device_change: bool,
    pub quality_priority: Vec<String>,
    pub media_device_id: String,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            power_save_blocker: true,
            max_output_channel_count: false,
            pause_on_device_change: false,
            quality_priority: DEFAULT_QUALITY_PRIORITY
                .iter()
                .map(|quality| (*quality).to_owned())
                .collect(),
            media_device_id: DEFAULT_MEDIA_DEVICE_ID.to_owned(),
        }
    }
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
    pub allowed_platforms: Vec<String>,
    pub auto_update: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

pub(crate) const SOURCE_PLATFORMS: [&str; 5] = ["kw", "kg", "tx", "wy", "mg"];

pub(crate) fn all_source_platforms() -> Vec<String> {
    SOURCE_PLATFORMS.map(String::from).into()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetMusicSourceOptionsRequest {
    pub id: i64,
    pub allowed_platforms: Vec<String>,
    pub auto_update: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshMusicSourceRequest {
    pub id: i64,
    pub automatic: bool,
    pub file: Option<ImportMusicSourceFileRequest>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicSourceRefresh {
    pub source: MusicSource,
    pub updated: bool,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserPlaylistKind {
    Liked,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistCoverMode {
    Auto,
    Track,
    Custom,
}

impl PlaylistCoverMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Track => "track",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPlaylist {
    pub id: i64,
    pub kind: UserPlaylistKind,
    pub title: String,
    pub description: String,
    pub track_count: u32,
    pub cover_mode: PlaylistCoverMode,
    pub cover_track_id: Option<i64>,
    pub cover: Option<Value>,
    pub custom_cover_data: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserTrack {
    pub id: i64,
    pub provider_id: String,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_seconds: u32,
    pub cover: Option<Value>,
    pub playback: Option<Value>,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPlaylistDetail {
    pub playlist: UserPlaylist,
    pub tracks: Vec<UserTrack>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserLibrary {
    pub liked_playlist: UserPlaylist,
    pub liked_tracks: Vec<UserTrack>,
    pub playlists: Vec<UserPlaylist>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserTrackInput {
    pub provider_id: String,
    pub track_id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_seconds: u32,
    pub cover: Option<Value>,
    pub playback: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetUserPlaylistRequest {
    pub id: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserPlaylistRequest {
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserPlaylistRequest {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetUserPlaylistCoverRequest {
    pub id: i64,
    pub cover_mode: PlaylistCoverMode,
    pub cover_track_id: Option<i64>,
    pub custom_cover_data: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteUserPlaylistRequest {
    pub id: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleLikedTrackRequest {
    pub track: UserTrackInput,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleLikedTrackResult {
    pub liked: bool,
    pub playlist: UserPlaylist,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkUserPlaylistRequest {
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub custom_cover_data: Option<String>,
    pub tracks: Vec<UserTrackInput>,
}
