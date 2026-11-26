#[cfg(desktop)]
mod desktop;
mod search;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        search::command::search_music,
        search::command::discover_playlists,
        search::playlist::load_playlist_tracks,
        search::cover::load_search_cover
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
