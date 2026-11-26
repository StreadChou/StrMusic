fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "search_music",
        "discover_playlists",
        "load_search_cover",
        "load_playlist_tracks",
        "save_favorite_playlist",
        "list_favorite_playlists",
        "remove_favorite_playlist",
        "write_user_file",
        "read_user_file",
        "delete_user_file",
    ]);
    let attributes = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(error) = tauri_build::try_build(attributes) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
