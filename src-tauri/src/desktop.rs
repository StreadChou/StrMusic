use tauri::{
    App, AppHandle, Builder, Context, Manager, WindowEvent, Wry,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

#[cfg(target_os = "macos")]
mod menu;

const MAIN_WINDOW: &str = "main";
const TRAY_ID: &str = "main-tray";

fn show_main_window(app: &AppHandle) -> tauri::Result<()> {
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or(tauri::Error::WindowNotFound)?;
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    if window.is_minimized()? {
        window.unminimize()?;
    }
    window.set_focus()
}

fn restore(app: &AppHandle) {
    if let Err(error) = show_main_window(app) {
        eprintln!("failed to restore StrMusic window: {error}");
    }
}

fn setup_tray(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    crate::storage::initialize(app.handle())?;
    crate::playback::initialize(app.handle());
    #[cfg(target_os = "macos")]
    {
        let locale = app
            .state::<crate::storage::AppStorage>()
            .get_app_settings()?
            .locale;
        menu::apply(app.handle(), &locale)?;
    }
    let show = MenuItem::with_id(app, "tray-show", "显示主窗口", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "退出 StrMusic", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let icon = app
        .default_window_icon()
        .ok_or("missing StrMusic tray icon")?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon.clone())
        .tooltip("StrMusic")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-show" => restore(app),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub(crate) fn set_status_bar_lyric(app: &AppHandle, text: &str) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    if text.is_empty() {
        tray.set_title(None::<&str>)
    } else {
        tray.set_title(Some(text))
    }
}

pub fn run(builder: Builder<Wry>, mut context: Context<Wry>) -> tauri::Result<()> {
    let main = context
        .config_mut()
        .app
        .windows
        .iter_mut()
        .find(|window| window.label == MAIN_WINDOW)
        .ok_or(tauri::Error::WindowNotFound)?;
    main.transparent = true;
    main.background_color = None;
    #[cfg(target_os = "macos")]
    {
        main.background_throttling =
            Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
    }

    #[cfg(target_os = "macos")]
    let builder = builder.enable_macos_default_menu(false);

    let app = builder
        .setup(setup_tray)
        .on_window_event(|window, event| {
            if window.label() == MAIN_WINDOW
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    eprintln!("failed to hide StrMusic window: {error}");
                }
            }
        })
        .build(context)?;
    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } = _event
        {
            restore(_app);
        }
    });
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn apply_app_locale(app: &AppHandle, locale: &str) -> tauri::Result<()> {
    menu::apply(app, locale)
}
