#[cfg(target_os = "android")]
pub(crate) mod android;
#[cfg(target_os = "android")]
mod android_reader;
pub(crate) mod commands;
mod media;
mod models;
mod network;
#[cfg(desktop)]
pub(crate) mod now_playing;
mod probe;
mod runtime;
pub(crate) mod sleep;
mod stream;

pub use media::MEDIA_PROTOCOL as MEDIA_PROTOCOL_NAME;
pub use media::handle_protocol as media_protocol_handler;
use runtime::PlaybackRuntime;
use tauri::{AppHandle, Manager};

pub fn initialize(app: &AppHandle) {
    app.manage(PlaybackRuntime::default());
    sleep::initialize(app);
}

pub fn media_protocol_name() -> &'static str {
    MEDIA_PROTOCOL_NAME
}
