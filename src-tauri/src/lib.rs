#[allow(non_snake_case)]
mod MusicSourceAdapter;
mod app_settings;
#[cfg(desktop)]
mod desktop;
mod locale;
mod platform_names;
mod playback;
mod playback_quality;
mod storage;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            MusicSourceAdapter::command::search_music,
            MusicSourceAdapter::command::discover_playlists,
            MusicSourceAdapter::command::load_playlist_tracks,
            MusicSourceAdapter::command::load_all_playlist_tracks,
            MusicSourceAdapter::command::load_search_cover,
            MusicSourceAdapter::command::load_track_cover,
            MusicSourceAdapter::command::load_track_lyrics,
            MusicSourceAdapter::command::list_ranking_boards,
            MusicSourceAdapter::command::load_ranking_tracks,
            MusicSourceAdapter::command::load_all_ranking_tracks,
            storage::command::save_favorite_playlist,
            storage::command::list_favorite_playlists,
            storage::command::remove_favorite_playlist,
            app_settings::get_app_settings,
            app_settings::update_app_settings,
            app_settings::set_status_bar_lyric,
            storage::command::get_user_library,
            storage::command::get_user_playlist,
            storage::command::create_user_playlist,
            storage::command::update_user_playlist,
            storage::command::set_user_playlist_cover,
            storage::command::delete_user_playlist,
            storage::command::toggle_liked_track,
            storage::command::fork_user_playlist,
            storage::command::write_user_file,
            storage::command::read_user_file,
            storage::command::delete_user_file,
            storage::command::list_music_sources,
            storage::command::import_music_source_from_file,
            storage::command::import_music_source_from_url,
            storage::command::update_music_source,
            storage::command::set_music_source_enabled,
            storage::command::delete_music_source,
            storage::command::reorder_music_sources,
            playback::commands::resolve_music_url,
            playback::commands::prefetch_music_url,
            playback::commands::resolve_next_music_url,
            playback::commands::confirm_music_url_playback,
            playback::commands::cancel_music_url_resolution,
            playback::commands::source_runtime_bootstrap,
            playback::commands::source_runtime_start,
            playback::commands::source_runtime_inited,
            playback::commands::source_runtime_failed,
            playback::commands::source_runtime_response,
            playback::commands::source_runtime_http,
            playback::sleep::set_playback_sleep_inhibitor
        ]);
    #[cfg(desktop)]
    let builder = builder.register_asynchronous_uri_scheme_protocol(
        playback::media_protocol_name(),
        playback::media_protocol_handler,
    );
    #[cfg(mobile)]
    let builder = builder.setup(|app| {
        storage::initialize(app.handle())?;
        playback::initialize(app.handle());
        Ok(())
    });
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
