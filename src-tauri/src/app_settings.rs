use crate::storage::{AppSettings, AppStorage, UpdateAppSettingsRequest};
use tauri::{AppHandle, State};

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
    #[cfg(target_os = "macos")]
    if let Err(error) = crate::desktop::apply_app_locale(&_app, &settings.locale) {
        eprintln!("failed to update the application menu locale: {error}");
    }
    Ok(settings)
}
