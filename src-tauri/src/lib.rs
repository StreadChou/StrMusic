#[allow(non_snake_case)]
mod MusicSourceAdapter;
#[cfg(desktop)]
mod desktop;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        MusicSourceAdapter::command::search_music,
        MusicSourceAdapter::command::discover_playlists,
        MusicSourceAdapter::command::load_playlist_tracks,
        MusicSourceAdapter::command::load_search_cover
    ]);
    let context = tauri::generate_context!();
    #[cfg(desktop)]
    let result = desktop::run(builder, context);
    #[cfg(mobile)]
    let result = builder.run(context);

    if let Err(error) = result {
        eprintln!("failed to run StrMusic: {error}");
        std::process::exit(1);
    }
}
