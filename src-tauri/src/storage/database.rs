use super::{error::StorageError, models::*};
use rusqlite::{Connection, params};
use serde_json::Value;
use std::{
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
}
