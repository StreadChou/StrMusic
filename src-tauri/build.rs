fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "search_music",
        "discover_playlists",
        "load_search_cover",
        "load_playlist_tracks",
    ]);
    let attributes = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(error) = tauri_build::try_build(attributes) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
