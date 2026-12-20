mod database;
mod error;
mod file_store;
pub mod models;
mod music_source;
mod settings;

pub(crate) use database::{Database, validate_custom_cover};
pub(crate) use error::StorageError;
use file_store::FileStore;
use music_source::{prepare_local_import, prepare_update, prepare_url_import};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

pub use models::*;
pub(crate) use models::{MusicSourceRuntimeConfig, MusicSourceRuntimeRef};
pub(crate) use music_source::{
    DownloadResolver, MAX_SCRIPT_BYTES, is_private_host, validate_remote_url,
};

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
    pub fn get_app_settings(&self) -> Result<AppSettings, StorageError> {
        self.database.get_app_settings()
    }

    pub fn update_app_settings(
        &self,
        request: UpdateAppSettingsRequest,
    ) -> Result<AppSettings, StorageError> {
        self.database.update_app_settings(request)
    }

    pub(crate) fn enabled_music_source_refs(
        &self,
        platform: &str,
    ) -> Result<Vec<MusicSourceRuntimeRef>, StorageError> {
        self.database.list_enabled_music_source_refs(platform)
    }
    pub(crate) fn music_source_runtime_config(
        &self,
        source: &MusicSourceRuntimeRef,
        platform: &str,
    ) -> Result<MusicSourceRuntimeConfig, StorageError> {
        self.database.music_source_runtime_config(source, platform)
    }
}

pub fn initialize(app: &AppHandle) -> Result<(), StorageError> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| StorageError::Io(std::io::Error::other(error.to_string())))?;
    app.manage(crate::sync::SyncManager::new(
        app_data_dir.join("sync-device.key"),
    ));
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
    pub fn get_user_library(storage: State<'_, AppStorage>) -> Result<UserLibrary, String> {
        storage.database().user_library().map_err(error)
    }

    #[tauri::command]
    pub fn get_user_playlist(
        request: GetUserPlaylistRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<UserPlaylistDetail, String> {
        storage.database().user_playlist(request.id).map_err(error)
    }

    #[tauri::command]
    pub fn create_user_playlist(
        request: CreateUserPlaylistRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<UserPlaylist, String> {
        storage
            .database()
            .create_user_playlist(request)
            .map_err(error)
    }

    #[tauri::command]
    pub fn update_user_playlist(
        request: UpdateUserPlaylistRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<UserPlaylist, String> {
        storage
            .database()
            .update_user_playlist(request)
            .map_err(error)
    }

    #[tauri::command]
    pub fn set_user_playlist_cover(
        request: SetUserPlaylistCoverRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<UserPlaylist, String> {
        storage
            .database()
            .set_user_playlist_cover(request)
            .map_err(error)
    }

    #[tauri::command]
    pub fn delete_user_playlist(
        request: DeleteUserPlaylistRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<(), String> {
        storage
            .database()
            .delete_user_playlist(request.id)
            .map_err(error)
    }

    #[tauri::command]
    pub fn toggle_liked_track(
        request: ToggleLikedTrackRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<ToggleLikedTrackResult, String> {
        storage
            .database()
            .toggle_liked_track(request)
            .map_err(error)
    }

    #[tauri::command]
    pub async fn fork_user_playlist(
        app: AppHandle,
        request: ForkUserPlaylistRequest,
    ) -> Result<UserPlaylistDetail, String> {
        tauri::async_runtime::spawn_blocking(move || {
            let storage = app.state::<AppStorage>();
            storage
                .database()
                .fork_user_playlist(request)
                .map_err(error)
        })
        .await
        .map_err(|cause| format!("保存 Fork 歌单失败: {cause}"))?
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

    #[tauri::command]
    pub fn list_music_sources(storage: State<'_, AppStorage>) -> Result<Vec<MusicSource>, String> {
        storage.database().list_music_sources().map_err(error)
    }

    #[tauri::command]
    pub fn import_music_source_from_file(
        request: ImportMusicSourceFileRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<MusicSource, String> {
        let prepared = prepare_local_import(request.content, request.file_name).map_err(error)?;
        storage
            .database()
            .insert_music_source(prepared)
            .map_err(error)
    }

    #[tauri::command]
    pub async fn import_music_source_from_url(
        request: ImportMusicSourceUrlRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<MusicSource, String> {
        let prepared = prepare_url_import(request.url).await.map_err(error)?;
        storage
            .database()
            .insert_music_source(prepared)
            .map_err(error)
    }

    #[tauri::command]
    pub fn update_music_source(
        request: UpdateMusicSourceRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<MusicSource, String> {
        let metadata = prepare_update(
            &request.name,
            &request.description,
            &request.author,
            &request.version,
            &request.homepage,
        )
        .map_err(error)?;
        storage
            .database()
            .update_music_source(request.id, metadata)
            .map_err(error)
    }

    #[tauri::command]
    pub fn set_music_source_options(
        request: SetMusicSourceOptionsRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<MusicSource, String> {
        storage
            .database()
            .set_music_source_options(request)
            .map_err(error)
    }

    #[tauri::command]
    pub async fn refresh_music_source(
        request: RefreshMusicSourceRequest,
        app: AppHandle,
    ) -> Result<MusicSourceRefresh, String> {
        let target = app
            .state::<AppStorage>()
            .database()
            .refresh_target(request.id, request.automatic)
            .map_err(error)?;
        let prepared = match (&target.source_url, request.file) {
            (Some(url), None) => prepare_url_import(url.clone()).await,
            (None, Some(file)) if !request.automatic => {
                prepare_local_import(file.content, file.file_name)
            }
            _ => return Err("请选择与音乐源导入方式匹配的更新方式".into()),
        }
        .map_err(error)?;
        tauri::async_runtime::spawn_blocking(move || {
            app.state::<AppStorage>()
                .database()
                .apply_source_refresh(target, prepared, request.automatic)
                .map_err(error)
        })
        .await
        .map_err(|_| "音乐源更新任务中断".to_string())?
    }

    #[tauri::command]
    pub fn set_music_source_enabled(
        request: SetMusicSourceEnabledRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<MusicSource, String> {
        storage
            .database()
            .set_music_source_enabled(request.id, request.enabled)
            .map_err(error)
    }

    #[tauri::command]
    pub fn delete_music_source(
        request: DeleteMusicSourceRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<(), String> {
        storage
            .database()
            .delete_music_source(request.id)
            .map_err(error)
    }

    #[tauri::command]
    pub fn reorder_music_sources(
        request: ReorderMusicSourcesRequest,
        storage: State<'_, AppStorage>,
    ) -> Result<Vec<MusicSource>, String> {
        storage
            .database()
            .reorder_music_sources(request.ids)
            .map_err(error)
    }
}
