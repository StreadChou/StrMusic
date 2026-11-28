#[cfg(desktop)]
mod desktop;

#[cfg(desktop)]
pub(crate) use desktop::{MusicResolutionResult, PlaybackRuntime};

#[cfg(not(desktop))]
#[derive(Default)]
pub struct PlaybackRuntime;
