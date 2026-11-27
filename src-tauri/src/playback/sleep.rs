use tauri::{AppHandle, Manager, State};

#[cfg(desktop)]
use std::sync::Mutex;

#[cfg(desktop)]
pub struct PlaybackSleepInhibitor(Mutex<Option<keepawake::KeepAwake>>);

#[cfg(mobile)]
pub struct PlaybackSleepInhibitor;

impl Default for PlaybackSleepInhibitor {
    fn default() -> Self {
        #[cfg(desktop)]
        {
            Self(Mutex::new(None))
        }
        #[cfg(mobile)]
        {
            Self
        }
    }
}

pub fn initialize(app: &AppHandle) {
    app.manage(PlaybackSleepInhibitor::default());
}

#[tauri::command]
pub fn set_playback_sleep_inhibitor(
    inhibitor: State<'_, PlaybackSleepInhibitor>,
    enabled: bool,
) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let mut current = inhibitor
            .0
            .lock()
            .map_err(|_| "防休眠状态已损坏".to_owned())?;
        if enabled {
            if current.is_none() {
                let awake = keepawake::Builder::default()
                    .idle(true)
                    .reason("StrMusic 正在播放音乐")
                    .app_name("StrMusic")
                    .app_reverse_domain("com.stread.strmusic")
                    .create()
                    .map_err(|error| format!("无法阻止系统休眠：{error}"))?;
                *current = Some(awake);
            }
        } else {
            current.take();
        }
    }
    #[cfg(mobile)]
    {
        let _ = (inhibitor, enabled);
    }
    Ok(())
}
