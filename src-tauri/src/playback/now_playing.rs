use playwire::{Capabilities, Event, MediaControls, PlaybackState, PlayerConfig, Repeat, Track};
use serde::{Deserialize, Serialize};
use std::{sync::Mutex, time::Duration};
use tauri::{
    AppHandle, Emitter, Manager, Wry,
    plugin::{Builder, TauriPlugin},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    track: Metadata,
    playing: bool,
    position_ms: u64,
    duration_ms: u64,
    next: bool,
    previous: bool,
    volume: f64,
    shuffle: bool,
    repeat: RepeatMode,
    artwork: Option<String>,
}

#[derive(Deserialize)]
struct Metadata {
    id: u64,
    title: String,
    artist: String,
    album: String,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RepeatMode {
    All,
    One,
    Off,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase", tag = "action", content = "value")]
enum Control {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    SeekTo(f64),
    SeekBy(f64),
    Volume(f64),
    Shuffle(bool),
    Repeat(RepeatMode),
}

fn control(event: Event) -> Option<Control> {
    Some(match event {
        Event::Play => Control::Play,
        Event::Pause => Control::Pause,
        Event::PlayPause => Control::Toggle,
        Event::Stop => Control::Stop,
        Event::Next => Control::Next,
        Event::Previous => Control::Previous,
        Event::SeekTo(position) => Control::SeekTo(position.as_secs_f64()),
        Event::SeekBy(seconds) => Control::SeekBy(seconds),
        Event::SetVolume(volume) => Control::Volume(volume),
        Event::SetShuffle(shuffle) => Control::Shuffle(shuffle),
        Event::SetRepeat(repeat) => Control::Repeat(match repeat {
            Repeat::All => RepeatMode::All,
            Repeat::One => RepeatMode::One,
            Repeat::Off => RepeatMode::Off,
        }),
        _ => return None,
    })
}

impl Snapshot {
    fn state(self, previous: Option<&Track>) -> Result<PlaybackState, String> {
        let metadata = self.track;
        if [&metadata.title, &metadata.artist, &metadata.album]
            .iter()
            .any(|value| value.chars().count() > 500 || value.contains('\0'))
            || self.duration_ms > 86_400_000
            || self.position_ms > 86_400_000
            || !(0.0..=1.0).contains(&self.volume)
        {
            return Err("无效的系统播放信息".into());
        }
        let id = metadata.id.to_string();
        // A platform backend may dereference artwork URLs. Only pass a verified
        // image data URI, never a path, a music source URL or a media token.
        let artwork_url = match self.artwork {
            Some(image) if image.len() <= 6 * 1024 * 1024 => {
                crate::storage::validate_custom_cover(&image).unwrap_or_default()
            }
            Some(_) => String::new(),
            None => previous
                .filter(|track| track.id == id)
                .map(|track| track.artwork_url.clone())
                .unwrap_or_default(),
        };
        let duration = (self.duration_ms > 0).then(|| Duration::from_millis(self.duration_ms));
        let position = Duration::from_millis(self.position_ms);
        Ok(PlaybackState {
            track: Some(Track {
                id,
                title: metadata.title,
                artists: vec![metadata.artist],
                album: metadata.album,
                artwork_url,
                ..Track::default()
            }),
            playing: self.playing,
            position: duration.map_or(position, |duration| position.min(duration)),
            duration,
            shuffle: self.shuffle,
            repeat: match self.repeat {
                RepeatMode::One => Repeat::One,
                RepeatMode::All => Repeat::All,
                RepeatMode::Off => Repeat::Off,
            },
            volume: self.volume,
            capabilities: Capabilities {
                can_go_next: self.next,
                can_go_previous: self.previous,
                can_seek: duration.is_some(),
            },
        })
    }
}

#[derive(Default)]
struct Session {
    controls: Option<MediaControls>,
    track: Option<Track>,
}

fn update(app: &AppHandle, snapshot: Option<Snapshot>) -> Result<(), String> {
    let session = app.state::<Mutex<Session>>();
    let mut session = session.lock().map_err(|_| "系统媒体会话不可用")?;
    let Some(snapshot) = snapshot else {
        *session = Session::default();
        return Ok(());
    };
    let state = snapshot.state(session.track.as_ref())?;
    if session.controls.is_none() {
        let config = PlayerConfig::new("StrMusic")
            .desktop_entry("StrMusic")
            .supported_uri_schemes(Vec::new());
        #[cfg(windows)]
        let config = {
            let window = app.get_webview_window("main").ok_or("主窗口不可用")?;
            config
                .hwnd(window.hwnd().map_err(|error| error.to_string())?.0 as u64)
                .app_media_id(app.config().identifier.clone())
        };
        let target = app.clone();
        let controls = MediaControls::new(config, move |event| {
            if let Some(command) = control(event) {
                let _ = target.emit_to("main", "media-control", command);
            }
        })
        .map_err(|error| error.to_string())?;
        session.controls = Some(controls);
    }
    if let Some(controls) = session.controls.as_mut()
        && let Err(error) = controls.set_state(&state)
    {
        *session = Session::default();
        return Err(error.to_string());
    }
    session.track = state.track;
    Ok(())
}

#[tauri::command]
pub async fn update_now_playing(app: AppHandle, snapshot: Option<Snapshot>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        tauri::async_runtime::spawn_blocking(move || update(&app, snapshot))
            .await
            .map_err(|e| e.to_string())?
    }
    #[cfg(not(target_os = "linux"))]
    {
        let (send, receive) = tokio::sync::oneshot::channel();
        let target = app.clone();
        app.run_on_main_thread(move || {
            let _ = send.send(update(&target, snapshot));
        })
        .map_err(|error| error.to_string())?;
        receive.await.map_err(|e| e.to_string())?
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("strmusic-now-playing")
        .js_init_script("window.__STRMUSIC_DESKTOP__ = true;")
        .setup(|app, _| {
            app.manage(Mutex::new(Session::default()));
            Ok(())
        })
        .on_event(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let _ = update(app, None);
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn publishes_track_and_clamps_progress_without_forwarding_a_remote_url() {
        let snapshot: Snapshot = serde_json::from_value(json!({
            "track": {"id": 7, "title":"Song", "album":"Album", "artist":"Artist"},
            "playing":true, "positionMs": 1500, "durationMs": 1200, "next":true,
            "previous":false, "shuffle":false, "repeat":"off", "volume":0.75,
            "artwork":"https://example.com/image.png"
        }))
        .expect("metadata");
        let state = snapshot.state(None).expect("playback state");
        let track = state.track.expect("track");
        assert_eq!(track.title, "Song");
        assert!(track.artwork_url.is_empty());
        assert!(track.url.is_empty());
        assert_eq!(state.position, Duration::from_millis(1200));
        assert!(!state.capabilities.can_go_previous);
    }

    #[test]
    fn translates_transport_actions_and_ignores_open_uri() {
        let seek = control(Event::SeekTo(Duration::from_millis(1250)));
        assert_eq!(
            serde_json::to_value(seek).expect("seek"),
            json!({"action":"seekTo", "value":1.25})
        );
        assert!(matches!(control(Event::PlayPause), Some(Control::Toggle)));
        assert!(control(Event::OpenUri("https://example.com".into())).is_none());
    }
}
