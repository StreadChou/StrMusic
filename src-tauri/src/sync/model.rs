use crate::storage::{LyricSettings, MusicSourceOrigin, UserTrackInput, WindowControlStyle};
use flate2::{Compression, bufread::GzDecoder, write::GzEncoder};
use ring::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    time::{SystemTime, UNIX_EPOCH},
};

pub type Result<T> = std::result::Result<T, String>;
pub const MAX_ARCHIVE: usize = 32 * 1024 * 1024;
pub const MAX_JSON: usize = 64 * 1024 * 1024;
pub const MAX_ASSETS: usize = 64 * 1024 * 1024;
pub const CORRUPT: &str = "存档格式或完整性校验失败，请检查同步目录或恢复历史版本";

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn hash(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn is_hex(s: &str, length: usize) -> bool {
    s.len() == length
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let json = serde_json::to_vec(value).map_err(|_| CORRUPT)?;
    if json.len() > MAX_JSON {
        return Err("存档解压后超过 64 MiB".into());
    }
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(&json).map_err(|_| CORRUPT)?;
    let data = gzip.finish().map_err(|_| CORRUPT)?;
    if data.len() > MAX_ARCHIVE {
        return Err("压缩存档超过 32 MiB".into());
    }
    Ok(data)
}

pub fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    if bytes.len() > MAX_ARCHIVE {
        return Err(CORRUPT.into());
    }
    let mut reader = GzDecoder::new(bytes);
    let mut json = Vec::new();
    reader
        .by_ref()
        .take(MAX_JSON as u64 + 1)
        .read_to_end(&mut json)
        .map_err(|_| CORRUPT)?;
    if json.len() > MAX_JSON || !reader.into_inner().is_empty() {
        return Err(CORRUPT.into());
    }
    serde_json::from_slice(&json).map_err(|_| CORRUPT.into())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Song {
    pub track: UserTrackInput,
    pub added_at: i64,
}

impl Song {
    pub fn key(&self) -> String {
        format!("{}:{}", self.track.provider_id, self.track.track_id)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Favorite {
    pub title: String,
    pub author: String,
    pub description: String,
    pub song_count: u32,
    pub cover: Option<Value>,
    pub favorited_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cover {
    #[default]
    Auto,
    Track(String),
    Custom(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Playlist {
    pub title: String,
    pub description: String,
    pub created_at: i64,
    pub cover: Cover,
    pub songs: Vec<Song>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    Desktop,
    Mobile,
}

impl Platform {
    pub const CURRENT: Self = if cfg!(mobile) {
        Self::Mobile
    } else {
        Self::Desktop
    };
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub locale: Option<String>,
    pub platform_names: BTreeMap<String, String>,
    pub window_control_style: Option<WindowControlStyle>,
    pub lyrics: LyricSettings,
    pub power_save_blocker: bool,
    pub max_output_channel_count: bool,
    pub pause_on_device_change: bool,
    pub quality_priority: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        let settings = crate::storage::AppSettings::default();
        Self {
            locale: None,
            platform_names: settings.platform_names,
            window_control_style: None,
            lyrics: settings.lyrics,
            power_save_blocker: settings.playback.power_save_blocker,
            max_output_channel_count: settings.playback.max_output_channel_count,
            pause_on_device_change: settings.playback.pause_on_device_change,
            quality_priority: settings.playback.quality_priority,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceScript {
    pub digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_digest: Option<String>,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub homepage: String,
    pub origin: MusicSourceOrigin,
    pub source_url: Option<String>,
    pub file_name: Option<String>,
    pub enabled: bool,
    #[serde(default = "crate::storage::all_source_platforms")]
    pub allowed_platforms: Vec<String>,
    #[serde(default)]
    pub auto_update: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl SourceScript {
    pub fn identity(&self) -> &str {
        self.initial_digest.as_deref().unwrap_or(&self.digest)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub schema_version: u8,
    pub playlists: BTreeMap<String, Playlist>,
    pub favorites: BTreeMap<String, Favorite>,
    #[serde(default)]
    pub music_sources: Vec<SourceScript>,
    #[serde(default)]
    pub settings: BTreeMap<Platform, Preferences>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    pub liked: usize,
    pub playlists: usize,
    pub tracks: usize,
    pub favorites: usize,
    pub music_sources: usize,
    pub desktop_settings: bool,
    pub mobile_settings: bool,
}

impl Library {
    pub fn has_content(&self) -> bool {
        self.playlists != Self::empty().playlists
            || !self.favorites.is_empty()
            || !self.music_sources.is_empty()
            || self.settings.values().any(|s| *s != Preferences::default())
    }

    pub fn project(&mut self, platform: Platform, enabled: bool) {
        self.settings.retain(|key, _| enabled && *key == platform);
    }

    pub fn empty() -> Self {
        let liked = Playlist {
            title: "我喜欢的音乐".into(),
            description: String::new(),
            created_at: 0,
            cover: Cover::Auto,
            songs: vec![],
        };
        Self {
            schema_version: 2,
            playlists: BTreeMap::from([("liked".into(), liked)]),
            favorites: BTreeMap::new(),
            music_sources: Vec::new(),
            settings: BTreeMap::new(),
        }
    }
    pub fn summary(&self) -> Summary {
        Summary {
            liked: self.playlists.get("liked").map_or(0, |p| p.songs.len()),
            playlists: self.playlists.len().saturating_sub(1),
            tracks: self.playlists.values().map(|p| p.songs.len()).sum(),
            favorites: self.favorites.len(),
            music_sources: self.music_sources.len(),
            desktop_settings: self.settings.contains_key(&Platform::Desktop),
            mobile_settings: self.settings.contains_key(&Platform::Mobile),
        }
    }
    pub fn assets(&self) -> impl Iterator<Item = &String> {
        self.playlists.values().filter_map(|p| match &p.cover {
            Cover::Custom(key) => Some(key),
            _ => None,
        })
    }
    pub fn large_deletion_from(&self, base: &Library) -> bool {
        let old = base.summary();
        let new = self.summary();
        [
            (old.liked, new.liked),
            (old.playlists, new.playlists),
            (old.tracks, new.tracks),
            (old.favorites, new.favorites),
            (old.music_sources, new.music_sources),
        ]
        .into_iter()
        .any(|(a, b)| (a > 0 && b == 0) || (a.saturating_sub(b) >= 50 && b * 2 < a))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    pub library: Library,
    pub assets: BTreeMap<String, String>,
    #[serde(default)]
    pub scripts: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: i64,
    pub saved_at: i64,
    pub summary: Summary,
}
