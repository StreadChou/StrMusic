mod search;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(error) = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            search::command::search_music,
            search::playlist::load_playlist_tracks,
            search::cover::load_search_cover
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("failed to run StrMusic: {error}");
        std::process::exit(1);
    }
}
