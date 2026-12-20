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
mod sync;
mod update;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .manage(update::UpdateManager::default())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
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
            update::check_app_update,
            update::download_app_update,
            update::cancel_app_update,
            app_settings::set_status_bar_lyric,
            storage::command::get_user_library,
            sync::library_sync_status,
            sync::transfer::export_sync_config,
            sync::transfer::qr::export_sync_qr,
            #[cfg(mobile)]
            sync::transfer::qr::mobile::scan_sync_qr,
            sync::transfer::import_sync_config,
            sync::browse_webdav_directory,
            sync::configure_library_sync,
            sync::run_library_sync,
            sync::restore_library_backup,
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
            storage::command::set_music_source_options,
            storage::command::refresh_music_source,
            storage::command::delete_music_source,
            storage::command::reorder_music_sources,
            playback::commands::resolve_music_url,
            playback::commands::prefetch_music_url,
            playback::commands::resolve_next_music_url,
            playback::commands::confirm_music_url_playback,
            playback::commands::cancel_music_url_resolution,
            playback::commands::close_media_stream,
            #[cfg(target_os = "android")]
            playback::android::android_playback,
            #[cfg(target_os = "android")]
            playback::android::android_predict,
            #[cfg(desktop)]
            playback::now_playing::update_now_playing,
            playback::sleep::set_playback_sleep_inhibitor
        ]);
    #[cfg(mobile)]
    let builder = builder.plugin(sync::transfer::qr::mobile::scanner_plugin());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(playback::android::plugin());
    #[cfg(desktop)]
    let builder = builder.plugin(playback::now_playing::plugin());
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
