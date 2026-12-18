use crate::storage::UserTrackInput;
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub schema_version: u8,
    pub playlists: BTreeMap<String, Playlist>,
    pub favorites: BTreeMap<String, Favorite>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub liked: usize,
    pub playlists: usize,
    pub tracks: usize,
    pub favorites: usize,
}

impl Library {
    pub fn empty() -> Self {
        let liked = Playlist {
            title: "我喜欢的音乐".into(),
            description: String::new(),
            created_at: 0,
            cover: Cover::Auto,
            songs: vec![],
        };
        Self {
            schema_version: 1,
            playlists: BTreeMap::from([("liked".into(), liked)]),
            favorites: BTreeMap::new(),
        }
    }
    pub fn summary(&self) -> Summary {
        Summary {
            liked: self.playlists.get("liked").map_or(0, |p| p.songs.len()),
            playlists: self.playlists.len().saturating_sub(1),
            tracks: self.playlists.values().map(|p| p.songs.len()).sum(),
            favorites: self.favorites.len(),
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
        ]
        .into_iter()
        .any(|(a, b)| (a > 0 && b == 0) || (a.saturating_sub(b) >= 50 && b * 2 < a))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    pub library: Library,
    pub assets: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: i64,
    pub saved_at: i64,
    pub summary: Summary,
}
