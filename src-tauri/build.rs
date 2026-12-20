fn main() {
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        println!("cargo:rerun-if-env-changed=DEP_TAURI_IOS_LIBRARY_PATH");
        tauri_utils::build::link_apple_library("SyncScanner", "ios-scanner");
    }

    let commands = tauri_build::AppManifest::new().commands(&[
        "search_music",
        "discover_playlists",
        "load_search_cover",
        "load_track_cover",
        "load_track_lyrics",
        "load_playlist_tracks",
        "load_all_playlist_tracks",
        "list_ranking_boards",
        "load_ranking_tracks",
        "load_all_ranking_tracks",
        "save_favorite_playlist",
        "list_favorite_playlists",
        "remove_favorite_playlist",
        "get_app_settings",
        "update_app_settings",
        "check_app_update",
        "download_app_update",
        "cancel_app_update",
        "set_status_bar_lyric",
        "get_user_library",
        "library_sync_status",
        "export_sync_config",
        "export_sync_qr",
        "scan_sync_qr",
        "import_sync_config",
        "browse_webdav_directory",
        "configure_library_sync",
        "run_library_sync",
        "restore_library_backup",
        "get_user_playlist",
        "create_user_playlist",
        "update_user_playlist",
        "set_user_playlist_cover",
        "delete_user_playlist",
        "toggle_liked_track",
        "fork_user_playlist",
        "write_user_file",
        "read_user_file",
        "delete_user_file",
        "list_music_sources",
        "import_music_source_from_file",
        "import_music_source_from_url",
        "update_music_source",
        "set_music_source_enabled",
        "set_music_source_options",
        "refresh_music_source",
        "delete_music_source",
        "reorder_music_sources",
        "resolve_music_url",
        "prefetch_music_url",
        "resolve_next_music_url",
        "confirm_music_url_playback",
        "cancel_music_url_resolution",
        "android_playback",
        "android_predict",
        "update_now_playing",
        "close_media_stream",
        "set_playback_sleep_inhibitor",
    ]);
    let attributes = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(error) = tauri_build::try_build(attributes) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
