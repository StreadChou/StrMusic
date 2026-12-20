use super::{
    error::StorageError,
    models::*,
    music_source::{PreparedMusicSource, ScriptMetadata},
    settings,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_PLAYLIST_TRACKS: usize = 5000;
const MAX_CUSTOM_COVER_BYTES: usize = 4 * 1024 * 1024;
const MAX_TRACK_JSON_BYTES: usize = 16 * 1024;
mod library_sync;
mod source_sync;
mod source_update;

const SCHEMA_VERSION: i64 = 3;

pub struct Database {
    connection: Mutex<Connection>,
    platform: crate::sync::model::Platform,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        migrate(&connection)?;
        ensure_liked_playlist(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
            platform: crate::sync::model::Platform::CURRENT,
        })
    }

    pub fn platform(&self) -> crate::sync::model::Platform {
        self.platform
    }

    #[cfg(test)]
    pub fn with_platform(mut self, platform: crate::sync::model::Platform) -> Self {
        self.platform = platform;
        self
    }

    #[cfg(test)]
    pub fn import_test_script(&self, name: &str) -> MusicSource {
        let script = format!("/* @name {name} */\n// {name}");
        let source =
            super::music_source::prepare_local_import(script, format!("{name}.js")).unwrap();
        self.insert_music_source(source).unwrap()
    }

    #[cfg(test)]
    pub fn update_test_script(&self, source: MusicSource, version: &str) -> MusicSource {
        let script =
            format!("/*!\n * @version {version}\n */\nglobalThis.lx.send('inited', {{}});");
        let file = super::music_source::prepare_local_import(script, "source.js".into()).unwrap();
        self.apply_source_refresh(source, file, false)
            .unwrap()
            .source
    }

    #[cfg(test)]
    pub fn import_test_url_source(&self) -> MusicSource {
        let mut source = super::music_source::prepare_local_import(
            "/*!\n * @name URL source\n */\nglobalThis.lx.send('inited', {});".into(),
            "example.js".into(),
        )
        .unwrap();
        source.origin = MusicSourceOrigin::Url;
        source.file_name = None;
        source.source_url = Some("https://example.org/script.js".into());
        self.insert_music_source(source).unwrap()
    }

    pub fn save_favorite(
        &self,
        request: SaveFavoritePlaylistRequest,
    ) -> Result<FavoritePlaylist, StorageError> {
        let provider_id = clean_text(&request.provider_id, "平台编号", 32)?;
        let remote_id = clean_text(&request.remote_id, "外部歌单编号", 200)?;
        let title = clean_text(&request.title, "歌单标题", 500)?;
        let author = clean_optional_text(&request.author, 500);
        let description = clean_optional_text(&request.description, 2000);
        let cover = encode_json(request.cover)?;
        let now = unix_now();
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO favorite_playlists (provider_id, remote_id, title, author, description, song_count, cover_ref, favorited_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8) ON CONFLICT(provider_id, remote_id) DO UPDATE SET title = excluded.title, author = excluded.author, description = excluded.description, song_count = excluded.song_count, cover_ref = excluded.cover_ref, updated_at = excluded.updated_at",
            params![provider_id, remote_id, title, author, description, request.song_count, cover, now],
        )?;
        connection.query_row(
            "SELECT id, provider_id, remote_id, title, author, description, song_count, cover_ref, favorited_at, updated_at FROM favorite_playlists WHERE provider_id = ?1 AND remote_id = ?2",
            params![provider_id, remote_id],
            favorite_from_row,
        ).map_err(StorageError::from)
    }

    pub fn list_favorites(&self) -> Result<Vec<FavoritePlaylist>, StorageError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare("SELECT id, provider_id, remote_id, title, author, description, song_count, cover_ref, favorited_at, updated_at FROM favorite_playlists ORDER BY favorited_at DESC, id DESC")?;
        let rows = statement.query_map([], favorite_from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub fn get_app_settings(&self) -> Result<AppSettings, StorageError> {
        let connection = self.connection()?;
        settings::load(&connection)
    }

    pub fn update_app_settings(
        &self,
        request: UpdateAppSettingsRequest,
    ) -> Result<AppSettings, StorageError> {
        let connection = self.connection()?;
        settings::update(&connection, request)
    }

    pub fn remove_favorite(
        &self,
        request: RemoveFavoritePlaylistRequest,
    ) -> Result<(), StorageError> {
        let provider_id = clean_text(&request.provider_id, "平台编号", 32)?;
        let remote_id = clean_text(&request.remote_id, "外部歌单编号", 200)?;
        let connection = self.connection()?;
        connection.execute(
            "DELETE FROM favorite_playlists WHERE provider_id = ?1 AND remote_id = ?2",
            params![provider_id, remote_id],
        )?;
        Ok(())
    }

    pub fn user_library(&self) -> Result<UserLibrary, StorageError> {
        let connection = self.connection()?;
        let liked_playlist = liked_playlist(&connection)?;
        let liked_tracks =
            list_user_tracks(&connection, liked_playlist.id, UserTrackOrder::AddedAtDesc)?;
        let playlists = list_custom_playlists(&connection)?;
        Ok(UserLibrary {
            liked_playlist,
            liked_tracks,
            playlists,
        })
    }

    pub fn user_playlist(&self, id: i64) -> Result<UserPlaylistDetail, StorageError> {
        let connection = self.connection()?;
        let playlist = user_playlist_by_id(&connection, id)?;
        let order = if playlist.kind == UserPlaylistKind::Liked {
            UserTrackOrder::AddedAtDesc
        } else {
            UserTrackOrder::Playlist
        };
        let tracks = list_user_tracks(&connection, playlist.id, order)?;
        Ok(UserPlaylistDetail { playlist, tracks })
    }

    pub fn create_user_playlist(
        &self,
        request: CreateUserPlaylistRequest,
    ) -> Result<UserPlaylist, StorageError> {
        let title = clean_text(&request.title, "歌单名称", 120)?;
        let description = clean_optional_text(&request.description, 2000);
        let now = unix_now();
        let connection = self.connection()?;
        connection.execute(
            "INSERT INTO user_playlists (kind, title, description, cover_mode, created_at, updated_at) VALUES ('custom', ?1, ?2, 'auto', ?3, ?3)",
            params![title, description, now],
        )?;
        user_playlist_by_id(&connection, connection.last_insert_rowid())
    }

    pub fn update_user_playlist(
        &self,
        request: UpdateUserPlaylistRequest,
    ) -> Result<UserPlaylist, StorageError> {
        let title = clean_text(&request.title, "歌单名称", 120)?;
        let description = clean_optional_text(&request.description, 2000);
        let connection = self.connection()?;
        let playlist = user_playlist_by_id(&connection, request.id)?;
        if playlist.kind == UserPlaylistKind::Liked {
            return Err(StorageError::InvalidInput(
                "我喜欢的音乐名称不可修改".to_owned(),
            ));
        }
        connection.execute(
            "UPDATE user_playlists SET title = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
            params![title, description, unix_now(), request.id],
        )?;
        user_playlist_by_id(&connection, request.id)
    }

    pub fn set_user_playlist_cover(
        &self,
        request: SetUserPlaylistCoverRequest,
    ) -> Result<UserPlaylist, StorageError> {
        let connection = self.connection()?;
        let playlist = user_playlist_by_id(&connection, request.id)?;
        let (cover_track_id, custom_cover_data) = match request.cover_mode {
            PlaylistCoverMode::Auto => (None, None),
            PlaylistCoverMode::Track => {
                let track_id = request.cover_track_id.ok_or_else(|| {
                    StorageError::InvalidInput("请选择一张歌单内的歌曲封面".to_owned())
                })?;
                ensure_playlist_track(&connection, playlist.id, track_id)?;
                (Some(track_id), None)
            }
            PlaylistCoverMode::Custom => {
                let cover = request
                    .custom_cover_data
                    .ok_or_else(|| StorageError::InvalidInput("请上传并裁剪歌单封面".to_owned()))?;
                (None, Some(validate_custom_cover(&cover)?))
            }
        };
        connection.execute(
            "UPDATE user_playlists SET cover_mode = ?1, cover_track_id = ?2, custom_cover_data = ?3, updated_at = ?4 WHERE id = ?5",
            params![
                request.cover_mode.as_str(),
                cover_track_id,
                custom_cover_data,
                unix_now(),
                playlist.id,
            ],
        )?;
        user_playlist_by_id(&connection, playlist.id)
    }

    pub fn delete_user_playlist(&self, id: i64) -> Result<(), StorageError> {
        let connection = self.connection()?;
        let playlist = user_playlist_by_id(&connection, id)?;
        if playlist.kind == UserPlaylistKind::Liked {
            return Err(StorageError::InvalidInput(
                "我喜欢的音乐不能删除".to_owned(),
            ));
        }
        connection.execute("DELETE FROM user_playlists WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn toggle_liked_track(
        &self,
        request: ToggleLikedTrackRequest,
    ) -> Result<ToggleLikedTrackResult, StorageError> {
        let track = prepare_user_track(request.track)?;
        let now = unix_now();
        let connection = self.connection()?;
        let playlist = liked_playlist(&connection)?;
        let transaction = connection.unchecked_transaction()?;
        let existing: Option<i64> = transaction
            .query_row(
                "SELECT id FROM user_playlist_tracks WHERE playlist_id = ?1 AND provider_id = ?2 AND track_id = ?3",
                params![playlist.id, track.provider_id, track.track_id],
                |row| row.get(0),
            )
            .optional()?;
        let liked = existing.is_none();
        if let Some(track_id) = existing {
            transaction.execute("DELETE FROM user_playlist_tracks WHERE id = ?1", [track_id])?;
            transaction.execute(
                "UPDATE user_playlists SET cover_mode = 'auto', cover_track_id = NULL, updated_at = ?1 WHERE id = ?2 AND cover_mode = 'track' AND cover_track_id = ?3",
                params![now, playlist.id, track_id],
            )?;
        } else {
            let sort_order = next_track_order(&transaction, playlist.id)?;
            insert_user_track(&transaction, playlist.id, &track, now, sort_order)?;
        }
        transaction.execute(
            "UPDATE user_playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist.id],
        )?;
        transaction.commit()?;
        let playlist = user_playlist_by_id(&connection, playlist.id)?;
        Ok(ToggleLikedTrackResult { liked, playlist })
    }

    pub fn fork_user_playlist(
        &self,
        request: ForkUserPlaylistRequest,
    ) -> Result<UserPlaylistDetail, StorageError> {
        let title = clean_text(&request.title, "歌单名称", 120)?;
        let description = clean_optional_text(&request.description, 2000);
        if request.tracks.len() > MAX_PLAYLIST_TRACKS {
            return Err(StorageError::InvalidInput(format!(
                "单个歌单最多保存 {MAX_PLAYLIST_TRACKS} 首歌曲"
            )));
        }
        let mut tracks = Vec::with_capacity(request.tracks.len());
        let mut seen = BTreeSet::new();
        for input in request.tracks {
            let track = prepare_user_track(input)?;
            let key = format!("{}:{}", track.provider_id, track.track_id);
            if seen.insert(key) {
                tracks.push(track);
            }
        }
        let custom_cover = request
            .custom_cover_data
            .map(|cover| validate_custom_cover(&cover))
            .transpose()?;
        let cover_mode = if custom_cover.is_some() {
            PlaylistCoverMode::Custom
        } else {
            PlaylistCoverMode::Auto
        };
        let now = unix_now();
        let connection = self.connection()?;
        let transaction = connection.unchecked_transaction()?;
        transaction.execute(
            "INSERT INTO user_playlists (kind, title, description, cover_mode, custom_cover_data, created_at, updated_at) VALUES ('custom', ?1, ?2, ?3, ?4, ?5, ?5)",
            params![title, description, cover_mode.as_str(), custom_cover, now],
        )?;
        let playlist_id = transaction.last_insert_rowid();
        for (index, track) in tracks.iter().enumerate() {
            insert_user_track(&transaction, playlist_id, track, now, index as i64)?;
        }
        transaction.commit()?;
        let playlist = user_playlist_by_id(&connection, playlist_id)?;
        let tracks = list_user_tracks(&connection, playlist_id, UserTrackOrder::Playlist)?;
        Ok(UserPlaylistDetail { playlist, tracks })
    }

    pub fn list_music_sources(&self) -> Result<Vec<MusicSource>, StorageError> {
        let connection = self.connection()?;
        list_music_sources_with_connection(&connection)
    }

    pub(crate) fn list_enabled_music_source_refs(
        &self,
        platform: &str,
    ) -> Result<Vec<MusicSourceRuntimeRef>, StorageError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, name, updated_at FROM music_sources WHERE enabled = 1
             AND ?1 IN (SELECT value FROM json_each(allowed_platforms)) ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = statement.query_map([platform], |row| {
            Ok(MusicSourceRuntimeRef {
                id: row.get(0)?,
                name: row.get(1)?,
                updated_at: row.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    pub(crate) fn music_source_runtime_config(
        &self,
        source: &MusicSourceRuntimeRef,
        platform: &str,
    ) -> Result<MusicSourceRuntimeConfig, StorageError> {
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT id, name, description, author, version, homepage, updated_at, script FROM music_sources
                 WHERE id = ?1 AND enabled = 1 AND updated_at = ?2 AND ?3 IN (SELECT value FROM json_each(allowed_platforms))",
                params![source.id, source.updated_at, platform],
                |row| {
                    Ok(MusicSourceRuntimeConfig {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        author: row.get(3)?,
                        version: row.get(4)?,
                        homepage: row.get(5)?,
                        updated_at: row.get(6)?,
                        script: row.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| {
                StorageError::InvalidInput("音乐源不存在或已停用，请刷新后重试".to_owned())
            })
    }

    pub(super) fn insert_music_source(
        &self,
        source: PreparedMusicSource,
    ) -> Result<MusicSource, StorageError> {
        let connection = self.connection()?;
        let duplicate: Option<String> = connection
            .query_row(
                "SELECT name FROM music_sources WHERE script = ?1 OR initial_digest = ?2 LIMIT 1",
                params![
                    source.script,
                    crate::sync::model::hash(source.script.as_bytes())
                ],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(name) = duplicate {
            return Err(StorageError::InvalidInput(format!(
                "相同脚本的音乐源「{name}」已存在"
            )));
        }
        let next_order: i64 = connection.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM music_sources",
            [],
            |row| row.get(0),
        )?;
        let now = unix_now();
        connection.execute(
            "INSERT INTO music_sources (name, description, author, version, homepage, origin, source_url, file_name, script, script_bytes, enabled, sort_order, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, ?11, ?12, ?12)",
            params![
                source.name,
                source.description,
                source.author,
                source.version,
                source.homepage,
                source.origin.as_str(),
                source.source_url,
                source.file_name,
                source.script,
                source.script_bytes() as i64,
                next_order,
                now,
            ],
        )?;
        let id = connection.last_insert_rowid();
        music_source_by_id(&connection, id)
    }

    pub(super) fn update_music_source(
        &self,
        id: i64,
        metadata: ScriptMetadata,
    ) -> Result<MusicSource, StorageError> {
        let connection = self.connection()?;
        ensure_music_source_exists(&connection, id)?;
        connection.execute(
            "UPDATE music_sources SET name = ?1, description = ?2, author = ?3, version = ?4, homepage = ?5, updated_at = max(updated_at + 1, ?6) WHERE id = ?7",
            params![
                metadata.name,
                metadata.description,
                metadata.author,
                metadata.version,
                metadata.homepage,
                unix_now(),
                id,
            ],
        )?;
        music_source_by_id(&connection, id)
    }

    pub fn set_music_source_enabled(
        &self,
        id: i64,
        enabled: bool,
    ) -> Result<MusicSource, StorageError> {
        let connection = self.connection()?;
        ensure_music_source_exists(&connection, id)?;
        connection.execute(
            "UPDATE music_sources SET enabled = ?1, updated_at = max(updated_at + 1, ?2) WHERE id = ?3",
            params![if enabled { 1_i64 } else { 0 }, unix_now(), id],
        )?;
        music_source_by_id(&connection, id)
    }

    pub fn delete_music_source(&self, id: i64) -> Result<(), StorageError> {
        let connection = self.connection()?;
        let changed = connection.execute("DELETE FROM music_sources WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(StorageError::InvalidInput("音乐源不存在".to_owned()));
        }
        Ok(())
    }

    pub fn reorder_music_sources(&self, ids: Vec<i64>) -> Result<Vec<MusicSource>, StorageError> {
        let connection = self.connection()?;
        let existing = list_music_source_ids(&connection)?;
        let requested = ids.iter().copied().collect::<BTreeSet<_>>();
        if ids.len() != requested.len()
            || requested.len() != existing.len()
            || !existing.iter().all(|id| requested.contains(id))
        {
            return Err(StorageError::InvalidInput(
                "音乐源排序列表与当前数据不一致，请刷新后重试".to_owned(),
            ));
        }
        let transaction = connection.unchecked_transaction()?;
        for (index, id) in ids.into_iter().enumerate() {
            transaction.execute(
                "UPDATE music_sources SET sort_order = ?1 WHERE id = ?2",
                params![index as i64, id],
            )?;
        }
        transaction.commit()?;
        list_music_sources_with_connection(&connection)
    }

    fn connection(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StorageError> {
        self.connection
            .lock()
            .map_err(|_| StorageError::LockPoisoned)
    }
}

fn migrate(connection: &Connection) -> Result<(), StorageError> {
    connection.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);")?;
    let applied_versions = {
        let mut statement =
            connection.prepare("SELECT version FROM schema_migrations ORDER BY version")?;
        let rows = statement.query_map([], |row| row.get::<_, i64>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    if applied_versions.len() == 1 && applied_versions[0] == SCHEMA_VERSION {
        return Ok(());
    }

    if applied_versions.len() == 1 && applied_versions[0] > SCHEMA_VERSION {
        return Err(StorageError::InvalidInput(
            "数据库版本较新，请升级 StrMusic".into(),
        ));
    }
    // 旧开发版曾有多条迁移记录，先合并为 v1，再升级现有数据。
    let transaction = connection.unchecked_transaction()?;
    if applied_versions != [2] {
        transaction.execute_batch(include_str!("migrations/0001_initial.sql"))?;
        transaction.execute_batch(include_str!("migrations/0002_library_sync.sql"))?;
    }
    transaction.execute_batch(include_str!("migrations/0003_music_source_options.sql"))?;
    transaction.execute("DELETE FROM schema_migrations", [])?;
    transaction.execute(
        "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
        params![SCHEMA_VERSION, unix_now()],
    )?;
    transaction.commit()?;
    Ok(())
}

fn ensure_liked_playlist(connection: &Connection) -> Result<(), StorageError> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM user_playlists WHERE kind = 'liked')",
        [],
        |row| row.get(0),
    )?;
    if !exists {
        let now = unix_now();
        connection.execute(
            "INSERT INTO user_playlists (kind, title, description, cover_mode, created_at, updated_at) VALUES ('liked', '我喜欢的音乐', '', 'auto', ?1, ?1)",
            [now],
        )?;
    }
    Ok(())
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn clean_text(value: &str, field: &str, max_chars: usize) -> Result<String, StorageError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max_chars {
        return Err(StorageError::InvalidInput(format!(
            "{field}不能为空且不能超过 {max_chars} 个字符"
        )));
    }
    Ok(value.to_owned())
}

fn clean_optional_text(value: &str, max_chars: usize) -> String {
    value.trim().chars().take(max_chars).collect()
}

fn encode_json(value: Option<Value>) -> Result<Option<String>, StorageError> {
    value
        .map(|value| {
            serde_json::to_string(&value)
                .map_err(|error| StorageError::InvalidInput(error.to_string()))
        })
        .transpose()
}

fn decode_json(value: Option<String>) -> Result<Option<Value>, rusqlite::Error> {
    value
        .map(|value| {
            serde_json::from_str(&value).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })
        })
        .transpose()
}

const USER_PLAYLIST_SELECT: &str = "SELECT p.id, p.kind, p.title, p.description, (SELECT COUNT(*) FROM user_playlist_tracks t WHERE t.playlist_id = p.id), p.cover_mode, p.cover_track_id, CASE WHEN p.cover_mode = 'track' THEN (SELECT cover_ref FROM user_playlist_tracks WHERE id = p.cover_track_id AND playlist_id = p.id) WHEN p.cover_mode = 'auto' THEN (SELECT cover_ref FROM user_playlist_tracks WHERE playlist_id = p.id ORDER BY sort_order DESC, id DESC LIMIT 1) ELSE NULL END, p.custom_cover_data, p.created_at, p.updated_at FROM user_playlists p";

fn user_playlist_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserPlaylist> {
    let kind = match row.get::<_, String>(1)?.as_str() {
        "liked" => UserPlaylistKind::Liked,
        "custom" => UserPlaylistKind::Custom,
        _ => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Text,
                std::io::Error::new(std::io::ErrorKind::InvalidData, "未知的歌单类型").into(),
            ));
        }
    };
    let track_count = u32::try_from(row.get::<_, i64>(4)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            4,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })?;
    let cover_mode = match row.get::<_, String>(5)?.as_str() {
        "auto" => PlaylistCoverMode::Auto,
        "track" => PlaylistCoverMode::Track,
        "custom" => PlaylistCoverMode::Custom,
        _ => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                5,
                rusqlite::types::Type::Text,
                std::io::Error::new(std::io::ErrorKind::InvalidData, "未知的歌单封面模式").into(),
            ));
        }
    };
    Ok(UserPlaylist {
        id: row.get(0)?,
        kind,
        title: row.get(2)?,
        description: row.get(3)?,
        track_count,
        cover_mode,
        cover_track_id: row.get(6)?,
        cover: decode_json(row.get(7)?)?,
        custom_cover_data: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn user_track_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserTrack> {
    let duration_seconds = u32::try_from(row.get::<_, i64>(6)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })?;
    Ok(UserTrack {
        id: row.get(0)?,
        provider_id: row.get(1)?,
        track_id: row.get(2)?,
        title: row.get(3)?,
        artist: row.get(4)?,
        album: row.get(5)?,
        duration_seconds,
        cover: decode_json(row.get(7)?)?,
        playback: decode_json(row.get(8)?)?,
        added_at: row.get(9)?,
    })
}

fn liked_playlist(connection: &Connection) -> Result<UserPlaylist, StorageError> {
    connection
        .query_row(
            &format!("{USER_PLAYLIST_SELECT} WHERE p.kind = 'liked'"),
            [],
            user_playlist_from_row,
        )
        .optional()?
        .ok_or_else(|| StorageError::InvalidInput("我喜欢的音乐尚未初始化".to_owned()))
}

fn list_custom_playlists(connection: &Connection) -> Result<Vec<UserPlaylist>, StorageError> {
    let mut statement = connection.prepare(&format!(
        "{USER_PLAYLIST_SELECT} WHERE p.kind = 'custom' ORDER BY p.created_at DESC, p.id DESC"
    ))?;
    let rows = statement.query_map([], user_playlist_from_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

fn user_playlist_by_id(connection: &Connection, id: i64) -> Result<UserPlaylist, StorageError> {
    connection
        .query_row(
            &format!("{USER_PLAYLIST_SELECT} WHERE p.id = ?1"),
            [id],
            user_playlist_from_row,
        )
        .optional()?
        .ok_or_else(|| StorageError::InvalidInput("歌单不存在".to_owned()))
}

#[derive(Clone, Copy)]
enum UserTrackOrder {
    Playlist,
    AddedAtDesc,
}

fn list_user_tracks(
    connection: &Connection,
    playlist_id: i64,
    order: UserTrackOrder,
) -> Result<Vec<UserTrack>, StorageError> {
    let order = match order {
        UserTrackOrder::Playlist => "sort_order ASC, id ASC",
        UserTrackOrder::AddedAtDesc => "added_at DESC, id DESC",
    };
    let mut statement = connection.prepare(&format!(
        "SELECT id, provider_id, track_id, title, artist, album, duration_seconds, cover_ref, playback_ref, added_at FROM user_playlist_tracks WHERE playlist_id = ?1 ORDER BY {order}"
    ))?;
    let rows = statement.query_map([playlist_id], user_track_from_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

fn ensure_playlist_track(
    connection: &Connection,
    playlist_id: i64,
    track_id: i64,
) -> Result<(), StorageError> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM user_playlist_tracks WHERE id = ?1 AND playlist_id = ?2)",
        params![track_id, playlist_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(StorageError::InvalidInput(
            "所选封面歌曲不在此歌单中".to_owned(),
        ));
    }
    Ok(())
}

struct PreparedUserTrack {
    provider_id: String,
    track_id: String,
    title: String,
    artist: String,
    album: String,
    duration_seconds: u32,
    cover_ref: Option<String>,
    playback_ref: Option<String>,
}

fn prepare_user_track(input: UserTrackInput) -> Result<PreparedUserTrack, StorageError> {
    let provider_id = clean_text(&input.provider_id, "音乐平台", 16)?;
    if !matches!(provider_id.as_str(), "kw" | "kg" | "tx" | "wy" | "mg") {
        return Err(StorageError::InvalidInput("不支持的音乐平台".to_owned()));
    }
    let track_id = clean_identifier(&input.track_id, "歌曲编号", 200)?;
    let title = clean_text(&input.title, "歌曲标题", 500)?;
    let artist = clean_optional_text(&input.artist, 500);
    let album = clean_optional_text(&input.album, 500);
    if input.duration_seconds > 24 * 60 * 60 {
        return Err(StorageError::InvalidInput("歌曲时长无效".to_owned()));
    }
    let cover_ref = encode_limited_json(input.cover, "歌曲封面")?;
    let playback_ref = encode_limited_json(input.playback, "播放信息")?;
    Ok(PreparedUserTrack {
        provider_id,
        track_id,
        title,
        artist,
        album,
        duration_seconds: input.duration_seconds,
        cover_ref,
        playback_ref,
    })
}

fn insert_user_track(
    transaction: &Transaction<'_>,
    playlist_id: i64,
    track: &PreparedUserTrack,
    added_at: i64,
    sort_order: i64,
) -> Result<(), StorageError> {
    transaction.execute(
        "INSERT INTO user_playlist_tracks (playlist_id, provider_id, track_id, title, artist, album, duration_seconds, cover_ref, playback_ref, added_at, sort_order) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            playlist_id,
            track.provider_id,
            track.track_id,
            track.title,
            track.artist,
            track.album,
            track.duration_seconds,
            track.cover_ref,
            track.playback_ref,
            added_at,
            sort_order,
        ],
    )?;
    Ok(())
}

fn next_track_order(transaction: &Transaction<'_>, playlist_id: i64) -> Result<i64, StorageError> {
    transaction
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM user_playlist_tracks WHERE playlist_id = ?1",
            [playlist_id],
            |row| row.get(0),
        )
        .map_err(StorageError::from)
}

fn clean_identifier(value: &str, field: &str, max_chars: usize) -> Result<String, StorageError> {
    let value = clean_text(value, field, max_chars)?;
    if value.chars().any(char::is_control) {
        return Err(StorageError::InvalidInput(format!("{field}包含非法字符")));
    }
    Ok(value)
}

fn encode_limited_json(value: Option<Value>, field: &str) -> Result<Option<String>, StorageError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if !value.is_object() {
        return Err(StorageError::InvalidInput(format!("{field}格式无效")));
    }
    let encoded = serde_json::to_string(&value)
        .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
    if encoded.len() > MAX_TRACK_JSON_BYTES {
        return Err(StorageError::InvalidInput(format!("{field}数据过大")));
    }
    Ok(Some(encoded))
}

pub(crate) fn validate_custom_cover(value: &str) -> Result<String, StorageError> {
    let (header, payload) = value
        .split_once(',')
        .ok_or_else(|| StorageError::InvalidInput("封面图片格式无效".to_owned()))?;
    let expected = match header {
        "data:image/jpeg;base64" => ImageKind::Jpeg,
        "data:image/png;base64" => ImageKind::Png,
        "data:image/webp;base64" => ImageKind::Webp,
        _ => {
            return Err(StorageError::InvalidInput(
                "封面仅支持 JPEG、PNG 或 WebP 图片".to_owned(),
            ));
        }
    };
    let bytes = STANDARD
        .decode(payload)
        .map_err(|_| StorageError::InvalidInput("封面图片 Base64 数据无效".to_owned()))?;
    if bytes.is_empty() || bytes.len() > MAX_CUSTOM_COVER_BYTES {
        return Err(StorageError::InvalidInput(
            "封面图片不能为空且不能超过 4 MB".to_owned(),
        ));
    }
    if !expected.matches(&bytes) {
        return Err(StorageError::InvalidInput(
            "封面图片内容与声明的格式不一致".to_owned(),
        ));
    }
    Ok(value.to_owned())
}

enum ImageKind {
    Jpeg,
    Png,
    Webp,
}

impl ImageKind {
    fn matches(&self, bytes: &[u8]) -> bool {
        match self {
            Self::Jpeg => bytes.starts_with(&[0xff, 0xd8, 0xff]),
            Self::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            Self::Webp => {
                bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP"
            }
        }
    }
}

fn favorite_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FavoritePlaylist> {
    Ok(FavoritePlaylist {
        id: row.get(0)?,
        provider_id: row.get(1)?,
        remote_id: row.get(2)?,
        title: row.get(3)?,
        author: row.get(4)?,
        description: row.get(5)?,
        song_count: row.get(6)?,
        cover: decode_json(row.get(7)?)?,
        favorited_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

const MUSIC_SOURCE_COLUMNS: &str = "id, name, description, author, version, homepage, origin, source_url, file_name, script_bytes, enabled, sort_order, created_at, updated_at, allowed_platforms, auto_update";

fn list_music_sources_with_connection(
    connection: &Connection,
) -> Result<Vec<MusicSource>, StorageError> {
    let mut statement = connection.prepare(&format!(
        "SELECT {MUSIC_SOURCE_COLUMNS} FROM music_sources ORDER BY sort_order ASC, id ASC"
    ))?;
    let rows = statement.query_map([], music_source_from_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

fn list_music_source_ids(connection: &Connection) -> Result<Vec<i64>, StorageError> {
    let mut statement =
        connection.prepare("SELECT id FROM music_sources ORDER BY sort_order ASC, id ASC")?;
    let rows = statement.query_map([], |row| row.get(0))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)
}

fn ensure_music_source_exists(connection: &Connection, id: i64) -> Result<(), StorageError> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM music_sources WHERE id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(StorageError::InvalidInput("音乐源不存在".to_owned()));
    }
    Ok(())
}

fn music_source_by_id(connection: &Connection, id: i64) -> Result<MusicSource, StorageError> {
    connection
        .query_row(
            &format!("SELECT {MUSIC_SOURCE_COLUMNS} FROM music_sources WHERE id = ?1"),
            [id],
            music_source_from_row,
        )
        .optional()?
        .ok_or_else(|| StorageError::InvalidInput("音乐源不存在".to_owned()))
}

fn music_source_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MusicSource> {
    let origin = row.get::<_, String>(6)?;
    let origin = match origin.as_str() {
        "url" => MusicSourceOrigin::Url,
        "file" => MusicSourceOrigin::File,
        _ => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                std::io::Error::new(std::io::ErrorKind::InvalidData, "未知的音乐源导入来源").into(),
            ));
        }
    };
    let script_bytes = u64::try_from(row.get::<_, i64>(9)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            9,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })?;
    Ok(MusicSource {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        author: row.get(3)?,
        version: row.get(4)?,
        homepage: row.get(5)?,
        origin,
        source_url: row.get(7)?,
        file_name: row.get(8)?,
        script_bytes,
        enabled: row.get::<_, i64>(10)? != 0,
        sort_order: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        allowed_platforms: serde_json::from_str(&row.get::<_, String>(14)?).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                14,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        auto_update: row.get(15)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_updates_lists_and_removes_favorites() {
        let path = std::env::temp_dir().join(format!(
            "strmusic-favorites-{}-{}.db",
            std::process::id(),
            unix_now()
        ));
        let database = Database::open(&path).expect("database");
        let request = SaveFavoritePlaylistRequest {
            provider_id: "test-provider".to_owned(),
            remote_id: "123".to_owned(),
            title: "收藏歌单".to_owned(),
            author: "作者".to_owned(),
            description: "描述".to_owned(),
            song_count: 2,
            cover: Some(serde_json::json!({ "kind": "image" })),
        };
        let favorite = database.save_favorite(request.clone()).expect("save");
        assert_eq!(database.list_favorites().expect("list").len(), 1);
        let updated = database
            .save_favorite(SaveFavoritePlaylistRequest {
                title: "更新后的歌单".to_owned(),
                ..request
            })
            .expect("update");
        assert_eq!(favorite.id, updated.id);
        database
            .remove_favorite(RemoveFavoritePlaylistRequest {
                provider_id: "test-provider".to_owned(),
                remote_id: "123".to_owned(),
            })
            .expect("remove");
        assert!(database.list_favorites().expect("list").is_empty());
        drop(database);
        std::fs::remove_file(&path).expect("cleanup database");
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn loads_system_locale_without_persisting_and_saves_explicit_locale() {
        let path = std::env::temp_dir().join(format!(
            "strmusic-settings-{}-{}.db",
            std::process::id(),
            unix_now()
        ));
        let database = Database::open(&path).expect("database");
        let connection = database.connection().expect("settings migration");
        let migration_versions = connection
            .prepare("SELECT version FROM schema_migrations ORDER BY version")
            .expect("prepare migration versions")
            .query_map([], |row| row.get::<_, i64>(0))
            .expect("read migration versions")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect migration versions");
        assert_eq!(migration_versions, vec![SCHEMA_VERSION]);
        drop(connection);
        let detected = database.get_app_settings().expect("detected settings");
        assert!(crate::locale::is_supported(&detected.locale));
        assert_eq!(
            detected.platform_names.get("kw").map(String::as_str),
            Some("小莪音乐")
        );
        assert_eq!(
            detected.platform_names.get("tx").map(String::as_str),
            Some("ICQ音乐")
        );
        assert_eq!(detected.window_control_style, None);
        assert_eq!(detected.lyrics, LyricSettings::default());
        assert_eq!(detected.playback, PlaybackSettings::default());
        assert!(detected.lyrics.show_translation);
        let connection = database.connection().expect("settings persistence");
        let stored_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM app_settings", [], |row| row.get(0))
            .expect("count stored settings");
        assert_eq!(stored_count, 0, "detected locale must not be persisted");
        drop(connection);

        let updated = database
            .update_app_settings(UpdateAppSettingsRequest {
                sync_settings: None,
                locale: Some("en-US".to_owned()),
                platform_names: None,
                window_control_style: None,
                lyrics: None,
                playback: None,
            })
            .expect("update settings");
        assert_eq!(updated.locale, "en-US");
        assert_eq!(updated.window_control_style, None);
        assert_eq!(
            database.get_app_settings().expect("stored settings"),
            updated
        );

        let updated = database
            .update_app_settings(UpdateAppSettingsRequest {
                sync_settings: None,
                locale: None,
                platform_names: None,
                window_control_style: Some(WindowControlStyle::Macos),
                lyrics: None,
                playback: None,
            })
            .expect("save window control style");
        assert_eq!(
            updated.window_control_style,
            Some(WindowControlStyle::Macos)
        );

        let lyric_settings = LyricSettings {
            show_translation: true,
            show_romanization: true,
            swap_translation_and_romanization: true,
            karaoke: true,
            playback_traditional: true,
            download_traditional: true,
            status_bar: true,
        };
        let updated = database
            .update_app_settings(UpdateAppSettingsRequest {
                sync_settings: None,
                locale: None,
                platform_names: None,
                window_control_style: None,
                lyrics: Some(lyric_settings.clone()),
                playback: None,
            })
            .expect("save lyric settings");
        assert_eq!(updated.lyrics, lyric_settings);

        let playback_settings = PlaybackSettings {
            power_save_blocker: false,
            max_output_channel_count: true,
            pause_on_device_change: true,
            quality_priority: vec![
                "320k".to_owned(),
                "flac".to_owned(),
                "128k".to_owned(),
                "flac24bit".to_owned(),
            ],
            media_device_id: "default".to_owned(),
        };
        let updated = database
            .update_app_settings(UpdateAppSettingsRequest {
                sync_settings: None,
                locale: None,
                platform_names: None,
                window_control_style: None,
                lyrics: None,
                playback: Some(playback_settings.clone()),
            })
            .expect("save playback settings");
        assert_eq!(updated.playback, playback_settings);

        assert!(
            database
                .update_app_settings(UpdateAppSettingsRequest {
                    sync_settings: None,
                    locale: Some("fr-FR".to_owned()),
                    platform_names: None,
                    window_control_style: None,
                    lyrics: None,
                    playback: None,
                })
                .is_err()
        );
        assert_eq!(
            database
                .get_app_settings()
                .expect("unchanged settings")
                .locale,
            "en-US"
        );

        let mut platform_names = updated.platform_names;
        platform_names.insert("kw".to_owned(), "我的音乐".to_owned());
        platform_names.insert("mg".to_owned(), "小沽精选".to_owned());
        database
            .update_app_settings(UpdateAppSettingsRequest {
                sync_settings: None,
                locale: None,
                platform_names: Some(platform_names),
                window_control_style: None,
                lyrics: None,
                playback: None,
            })
            .expect("save platform names");
        drop(database);

        let database = Database::open(&path).expect("reopen database");
        let stored = database.get_app_settings().expect("reloaded settings");
        assert_eq!(stored.window_control_style, Some(WindowControlStyle::Macos));
        assert_eq!(stored.lyrics, lyric_settings);
        assert_eq!(stored.playback, playback_settings);
        assert_eq!(
            stored.platform_names.get("kw").map(String::as_str),
            Some("我的音乐")
        );
        assert_eq!(
            stored.platform_names.get("mg").map(String::as_str),
            Some("小沽精选")
        );
        assert!(
            database
                .update_app_settings(UpdateAppSettingsRequest {
                    sync_settings: None,
                    locale: None,
                    platform_names: Some(std::collections::BTreeMap::from([(
                        "kw".to_owned(),
                        "  ".to_owned(),
                    )])),
                    window_control_style: None,
                    lyrics: None,
                    playback: None,
                })
                .is_err()
        );
        assert!(
            database
                .update_app_settings(UpdateAppSettingsRequest {
                    sync_settings: None,
                    locale: None,
                    platform_names: Some(std::collections::BTreeMap::from([(
                        "unknown".to_owned(),
                        "未知平台".to_owned(),
                    )])),
                    window_control_style: None,
                    lyrics: None,
                    playback: None,
                })
                .is_err()
        );
        assert_eq!(
            database
                .get_app_settings()
                .expect("unchanged platform names")
                .platform_names
                .get("kw")
                .map(String::as_str),
            Some("我的音乐")
        );
        assert!(
            database
                .update_app_settings(UpdateAppSettingsRequest {
                    sync_settings: None,
                    locale: None,
                    platform_names: None,
                    window_control_style: None,
                    lyrics: None,
                    playback: Some(PlaybackSettings {
                        quality_priority: vec!["320k".to_owned(), "320k".to_owned()],
                        ..playback_settings.clone()
                    }),
                })
                .is_err()
        );
        assert_eq!(
            database
                .get_app_settings()
                .expect("unchanged playback settings")
                .playback,
            playback_settings
        );
        let connection = database.connection().expect("settings persistence");
        connection
            .execute(
                "UPDATE app_settings SET value_json = ?1 WHERE key = ?2",
                params!["\"unsupported\"", "general.window_control_style"],
            )
            .expect("store invalid window style");
        drop(connection);
        assert_eq!(
            database
                .get_app_settings()
                .expect("fallback window style")
                .window_control_style,
            None
        );
        let connection = database.connection().expect("settings persistence");
        connection
            .execute(
                "UPDATE app_settings SET value_json = ?1 WHERE key = ?2",
                params!["{\"karaoke\":\"yes\"}", "lyrics.settings"],
            )
            .expect("store invalid lyric settings");
        drop(connection);
        assert_eq!(
            database
                .get_app_settings()
                .expect("fallback lyric settings")
                .lyrics,
            LyricSettings::default()
        );

        drop(database);
        std::fs::remove_file(&path).expect("cleanup database");
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn manages_music_source_lifecycle_and_order() {
        let path = std::env::temp_dir().join(format!(
            "strmusic-music-sources-{}-{}.db",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        ));
        let database = Database::open(&path).expect("database");
        let first = database
            .insert_music_source(
                super::super::music_source::prepare_local_import(
                    "/*\n * @name 源 A\n * @description 第一个源\n * @author A\n */\nconsole.log('a');"
                        .to_owned(),
                    "a.js".to_owned(),
                )
                .expect("prepare first"),
            )
            .expect("insert first");
        let second = database
            .insert_music_source(
                super::super::music_source::prepare_local_import(
                    "/*\n * @name 源 B\n */\nconsole.log('b');".to_owned(),
                    "b.js".to_owned(),
                )
                .expect("prepare second"),
            )
            .expect("insert second");
        assert_eq!(
            database
                .list_music_sources()
                .expect("list")
                .iter()
                .map(|source| source.id)
                .collect::<Vec<_>>(),
            vec![first.id, second.id]
        );
        assert!(
            database
                .insert_music_source(
                    super::super::music_source::prepare_local_import(
                        "/*\n * @name 源 A\n * @description 第一个源\n * @author A\n */\nconsole.log('a');"
                            .to_owned(),
                        "a.js".to_owned(),
                    )
                    .expect("prepare duplicate"),
                )
                .is_err()
        );
        let updated = database
            .update_music_source(
                first.id,
                super::super::music_source::prepare_update(
                    "源 A（更新）",
                    "更新描述",
                    "Alice",
                    "2.0.0",
                    "https://example.com",
                )
                .expect("prepare update"),
            )
            .expect("update");
        assert_eq!(updated.name, "源 A（更新）");
        assert_eq!(updated.version, "2.0.0");
        assert!(updated.enabled);
        let disabled = database
            .set_music_source_enabled(first.id, false)
            .expect("disable");
        assert!(!disabled.enabled);
        assert_eq!(
            database
                .reorder_music_sources(vec![second.id, first.id])
                .expect("reorder")
                .iter()
                .map(|source| source.id)
                .collect::<Vec<_>>(),
            vec![second.id, first.id]
        );
        database
            .delete_music_source(second.id)
            .expect("delete second");
        assert_eq!(database.list_music_sources().expect("list").len(), 1);
        drop(database);
        std::fs::remove_file(&path).expect("cleanup database");
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn manages_liked_tracks_and_custom_playlists_with_covers() {
        let path = std::env::temp_dir().join(format!(
            "strmusic-user-playlists-{}-{}.db",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        ));
        let database = Database::open(&path).expect("database");
        let empty = database.user_library().expect("empty library");
        assert_eq!(empty.liked_playlist.title, "我喜欢的音乐");
        assert!(empty.liked_tracks.is_empty());
        assert!(empty.playlists.is_empty());

        let created = database
            .create_user_playlist(CreateUserPlaylistRequest {
                title: "通勤".to_owned(),
                description: "早上的歌".to_owned(),
            })
            .expect("create playlist");
        assert_eq!(created.track_count, 0);
        let cover = json_cover("https://img1.kuwo.cn/cover.jpg");
        let first_track = UserTrackInput {
            provider_id: "kw".to_owned(),
            track_id: "track-1".to_owned(),
            title: "第一首".to_owned(),
            artist: "歌手".to_owned(),
            album: "专辑".to_owned(),
            duration_seconds: 180,
            cover: Some(cover.clone()),
            playback: None,
        };
        let liked = database
            .toggle_liked_track(ToggleLikedTrackRequest {
                track: first_track.clone(),
            })
            .expect("like track");
        assert!(liked.liked);
        assert_eq!(liked.playlist.track_count, 1);
        assert_eq!(liked.playlist.cover, Some(cover.clone()));

        for (id, title) in [("track-2", "第二首"), ("track-3", "第三首")] {
            database
                .toggle_liked_track(ToggleLikedTrackRequest {
                    track: UserTrackInput {
                        provider_id: "kw".to_owned(),
                        track_id: id.to_owned(),
                        title: title.to_owned(),
                        artist: "歌手".to_owned(),
                        album: "专辑".to_owned(),
                        duration_seconds: 200,
                        cover: None,
                        playback: None,
                    },
                })
                .expect("like additional track");
        }
        let liked_library = database.user_library().expect("liked library");
        assert_eq!(
            liked_library
                .liked_tracks
                .iter()
                .map(|track| track.track_id.as_str())
                .collect::<Vec<_>>(),
            vec!["track-3", "track-2", "track-1"]
        );
        let liked_detail = database
            .user_playlist(liked_library.liked_playlist.id)
            .expect("liked playlist detail");
        assert_eq!(
            liked_detail
                .tracks
                .iter()
                .map(|track| track.track_id.as_str())
                .collect::<Vec<_>>(),
            vec!["track-3", "track-2", "track-1"]
        );

        let unliked = database
            .toggle_liked_track(ToggleLikedTrackRequest { track: first_track })
            .expect("unlike track");
        assert!(!unliked.liked);
        assert_eq!(unliked.playlist.track_count, 2);

        let png_cover = "data:image/png;base64,iVBORw0KGgo=".to_owned();
        let with_cover = database
            .set_user_playlist_cover(SetUserPlaylistCoverRequest {
                id: created.id,
                cover_mode: PlaylistCoverMode::Custom,
                cover_track_id: None,
                custom_cover_data: Some(png_cover.clone()),
            })
            .expect("set custom cover");
        assert_eq!(with_cover.custom_cover_data, Some(png_cover.clone()));
        assert_eq!(with_cover.cover_mode, PlaylistCoverMode::Custom);
        assert!(
            database
                .set_user_playlist_cover(SetUserPlaylistCoverRequest {
                    id: created.id,
                    cover_mode: PlaylistCoverMode::Custom,
                    cover_track_id: None,
                    custom_cover_data: Some("data:image/png;base64,bm90IGFuIGltYWdl".to_owned()),
                })
                .is_err()
        );

        let forked = database
            .fork_user_playlist(ForkUserPlaylistRequest {
                title: "Forked".to_owned(),
                description: "整张复制".to_owned(),
                custom_cover_data: None,
                tracks: vec![
                    UserTrackInput {
                        provider_id: "kw".to_owned(),
                        track_id: "a".to_owned(),
                        title: "A".to_owned(),
                        artist: String::new(),
                        album: String::new(),
                        duration_seconds: 120,
                        cover: Some(json_cover("https://img1.kuwo.cn/a.jpg")),
                        playback: None,
                    },
                    UserTrackInput {
                        provider_id: "kw".to_owned(),
                        track_id: "b".to_owned(),
                        title: "B".to_owned(),
                        artist: String::new(),
                        album: String::new(),
                        duration_seconds: 140,
                        cover: Some(json_cover("https://img1.kuwo.cn/b.jpg")),
                        playback: None,
                    },
                ],
            })
            .expect("fork playlist");
        assert_eq!(forked.playlist.track_count, 2);
        assert_eq!(
            forked
                .tracks
                .iter()
                .map(|track| track.title.as_str())
                .collect::<Vec<_>>(),
            vec!["A", "B"]
        );
        assert_eq!(
            forked.playlist.cover,
            Some(json_cover("https://img1.kuwo.cn/b.jpg"))
        );
        database
            .delete_user_playlist(forked.playlist.id)
            .expect("delete fork");
        assert!(database.user_playlist(forked.playlist.id).is_err());
        database
            .delete_user_playlist(created.id)
            .expect("delete custom");
        assert!(
            database
                .delete_user_playlist(database.user_library().expect("library").liked_playlist.id)
                .is_err()
        );
        drop(database);
        std::fs::remove_file(&path).expect("cleanup database");
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn normalizes_pre_release_migration_history_before_upgrade() {
        let path = std::env::temp_dir().join(format!(
            "strmusic-consolidated-migration-{}-{}.db",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        ));
        let connection = Connection::open(&path).expect("legacy database");
        connection
            .execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);
                 INSERT INTO schema_migrations (version, applied_at) VALUES (1, 1), (2, 1), (3, 1);",
            )
            .expect("legacy migrations");
        drop(connection);

        let database = Database::open(&path).expect("database normalizes migration history");
        let library = database.user_library().expect("user library");
        assert_eq!(library.liked_playlist.title, "我喜欢的音乐");
        drop(database);

        let connection = Connection::open(&path).expect("verify database");
        let versions = {
            let mut statement = connection
                .prepare("SELECT version FROM schema_migrations ORDER BY version")
                .expect("prepare migrations");
            let rows = statement
                .query_map([], |row| row.get::<_, i64>(0))
                .expect("query migrations");
            rows.collect::<Result<Vec<_>, _>>()
                .expect("collect migrations")
        };
        assert_eq!(versions, vec![SCHEMA_VERSION]);
        let user_tables: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('user_playlists', 'user_playlist_tracks')",
                [],
                |row| row.get(0),
            )
            .expect("count user tables");
        assert_eq!(user_tables, 2);
        drop(connection);

        std::fs::remove_file(&path).expect("cleanup database");
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    fn json_cover(url: &str) -> Value {
        serde_json::json!({ "kind": "image", "url": url })
    }
}
