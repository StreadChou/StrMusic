fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "search_music",
        "discover_playlists",
        "load_search_cover",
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
        "get_user_library",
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
        "delete_music_source",
        "reorder_music_sources",
        "resolve_music_url",
        "source_runtime_bootstrap",
        "source_runtime_start",
        "source_runtime_inited",
        "source_runtime_failed",
        "source_runtime_response",
        "source_runtime_http",
    ]);
    let attributes = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(error) = tauri_build::try_build(attributes) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
