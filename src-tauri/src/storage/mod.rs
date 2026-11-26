mod database;
mod error;
mod file_store;
pub mod models;

use database::Database;
use error::StorageError;
use file_store::FileStore;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

pub use models::*;

pub struct AppStorage {
    database: Database,
    files: FileStore,
}

impl AppStorage {
    pub fn open(app_data_dir: PathBuf) -> Result<Self, StorageError> {
        std::fs::create_dir_all(&app_data_dir)?;
        let database = Database::open(&app_data_dir.join("strmusic.db"))?;
        let files = FileStore::new(app_data_dir.join("files"))?;
        Ok(Self { database, files })
    }

    pub fn database(&self) -> &Database {
        &self.database
    }
    pub fn files(&self) -> &FileStore {
        &self.files
    }
}

pub fn initialize(app: &AppHandle) -> Result<(), StorageError> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| StorageError::Io(std::io::Error::other(error.to_string())))?;
    app.manage(AppStorage::open(app_data_dir)?);
    Ok(())
}

pub mod command {
    use super::*;

    fn error(error: StorageError) -> String {
        error.to_string()
    }

    #[tauri::command]
    pub fn save_favorite_playlist(
        request: SaveFavoritePlaylistRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<FavoritePlaylist, String> {
        storage.database().save_favorite(request).map_err(error)
    }

    #[tauri::command]
    pub fn list_favorite_playlists(
        storage: State<'_, AppStorage>,
    ) -> Result<Vec<FavoritePlaylist>, String> {
        storage.database().list_favorites().map_err(error)
    }

    #[tauri::command]
    pub fn remove_favorite_playlist(
        request: RemoveFavoritePlaylistRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<(), String> {
        storage.database().remove_favorite(request).map_err(error)
    }

    #[tauri::command]
    pub fn write_user_file(
        namespace: String,
        key: String,
        data: Vec<u8>,
        storage: State<'_, AppStorage>,
    ) -> Result<(), String> {
        storage
            .files()
            .write_bytes(&namespace, &key, &data)
            .map(|_| ())
            .map_err(error)
    }

    #[tauri::command]
    pub fn read_user_file(
        namespace: String,
        key: String,
        storage: State<'_, AppStorage>,
    ) -> Result<Option<Vec<u8>>, String> {
        storage.files().read_bytes(&namespace, &key).map_err(error)
    }

    #[tauri::command]
    pub fn delete_user_file(
        namespace: String,
        key: String,
        storage: State<'_, AppStorage>,
    ) -> Result<bool, String> {
        storage.files().delete(&namespace, &key).map_err(error)
    }
}
