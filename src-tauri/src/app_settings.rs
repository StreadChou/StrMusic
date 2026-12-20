use crate::storage::{AppSettings, AppStorage, UpdateAppSettingsRequest};
use tauri::{AppHandle, State};

const MAX_STATUS_BAR_LYRIC_CHARS: usize = 160;

#[tauri::command]
pub fn get_app_settings(storage: State<'_, AppStorage>) -> Result<AppSettings, String> {
    storage
        .get_app_settings()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn update_app_settings(
    _app: AppHandle,
    request: UpdateAppSettingsRequest,
    storage: State<'_, AppStorage>,
) -> Result<AppSettings, String> {
    let settings = storage
        .update_app_settings(request)
        .map_err(|error| error.to_string())?;
    apply_native_settings(&_app, &settings);
    Ok(settings)
}

pub(crate) fn apply_native_settings(_app: &AppHandle, _settings: &AppSettings) {
    #[cfg(target_os = "macos")]
    if let Err(error) = crate::desktop::apply_app_locale(_app, &_settings.locale) {
        eprintln!("failed to update the application menu locale: {error}");
    }
    #[cfg(desktop)]
    if !_settings.lyrics.status_bar
        && let Err(error) = crate::desktop::set_status_bar_lyric(_app, "")
    {
        eprintln!("failed to clear the status bar lyric: {error}");
    }
}

#[tauri::command]
pub fn set_status_bar_lyric(app: AppHandle, text: String) -> Result<(), String> {
    let text = text.trim();
    if text.chars().count() > MAX_STATUS_BAR_LYRIC_CHARS {
        return Err("菜单栏歌词过长".to_owned());
    }
    if text.chars().any(char::is_control) {
        return Err("菜单栏歌词包含无效字符".to_owned());
    }
    #[cfg(desktop)]
    {
        crate::desktop::set_status_bar_lyric(&app, text).map_err(|error| error.to_string())
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Ok(())
    }
}
