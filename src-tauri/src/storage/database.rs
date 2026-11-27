use super::{
    error::StorageError,
    models::*,
    music_source::{PreparedMusicSource, ScriptMetadata},
    settings,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        migrate(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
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

    pub fn list_music_sources(&self) -> Result<Vec<MusicSource>, StorageError> {
        let connection = self.connection()?;
        list_music_sources_with_connection(&connection)
    }

    pub(crate) fn list_enabled_music_source_refs(
        &self,
    ) -> Result<Vec<MusicSourceRuntimeRef>, StorageError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, name, updated_at FROM music_sources WHERE enabled = 1 ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = statement.query_map([], |row| {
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
        id: i64,
    ) -> Result<MusicSourceRuntimeConfig, StorageError> {
        let connection = self.connection()?;
        connection
            .query_row(
                "SELECT id, name, description, author, version, homepage, updated_at, script FROM music_sources WHERE id = ?1 AND enabled = 1",
                [id],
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
                "SELECT name FROM music_sources WHERE script = ?1 LIMIT 1",
                [&source.script],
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
            "UPDATE music_sources SET name = ?1, description = ?2, author = ?3, version = ?4, homepage = ?5, updated_at = ?6 WHERE id = ?7",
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
            "UPDATE music_sources SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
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
    let current: i64 = connection.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current < 1 {
        let transaction = connection.unchecked_transaction()?;
        transaction.execute_batch(include_str!("migrations/0001_initial.sql"))?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![1_i64, unix_now()],
        )?;
        transaction.commit()?;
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

const MUSIC_SOURCE_COLUMNS: &str = "id, name, description, author, version, homepage, origin, source_url, file_name, script_bytes, enabled, sort_order, created_at, updated_at";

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
        assert_eq!(migration_versions, vec![1]);
        drop(connection);
        let detected = database.get_app_settings().expect("detected settings");
        assert!(crate::locale::is_supported(&detected.locale));
        let connection = database.connection().expect("settings persistence");
        let stored_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM app_settings", [], |row| row.get(0))
            .expect("count stored settings");
        assert_eq!(stored_count, 0, "detected locale must not be persisted");
        drop(connection);

        let updated = database
            .update_app_settings(UpdateAppSettingsRequest {
                locale: Some("en-US".to_owned()),
            })
            .expect("update settings");
        assert_eq!(updated.locale, "en-US");
        assert_eq!(
            database.get_app_settings().expect("stored settings"),
            updated
        );

        assert!(
            database
                .update_app_settings(UpdateAppSettingsRequest {
                    locale: Some("fr-FR".to_owned()),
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
}
