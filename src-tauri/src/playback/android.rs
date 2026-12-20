use super::{
    commands::{next_candidate, prefetch_validated, resolve_validated},
    models::{
        PlaybackTrack, ResolveMusicUrlRequest, ResolvedMusicUrl, ValidatedPlaybackRequest,
        validate_request,
    },
    runtime::PlaybackRuntime,
    stream::RequestedRange,
};
use crate::{
    MusicSourceAdapter::{command::load_search_cover, models::CoverRef},
    playback_quality::normalize_quality_priority,
    storage::AppStorage,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::VecDeque, sync::Mutex};
use tauri::{
    AppHandle, Emitter, Manager, Wry,
    async_runtime::{JoinHandle, spawn},
    ipc::Channel,
    plugin::{Builder, PluginHandle, TauriPlugin},
};

#[derive(Deserialize)]
pub struct QueueItem {
    source: String,
    track: PlaybackTrack,
    cover: Option<CoverRef>,
}

struct QueueEntry {
    request: Result<ValidatedPlaybackRequest, String>,
    cover: Option<CoverRef>,
}

impl QueueItem {
    fn into_entry(mut self, qualities: &[String]) -> QueueEntry {
        let cover = self.cover.take().filter(|cover| match cover {
            CoverRef::Image { url } => url.len() <= 4096,
            CoverRef::Kugou { hash } => hash.len() == 32,
        });
        QueueEntry {
            request: self.validate(qualities),
            cover,
        }
    }

    fn validate(self, qualities: &[String]) -> Result<ValidatedPlaybackRequest, String> {
        validate_request(ResolveMusicUrlRequest {
            source: self.source,
            track: self.track,
            qualities: Some(qualities.to_vec()),
            quality: None,
        })
    }
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Repeat {
    All,
    One,
    Off,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Options {
    repeat: Repeat,
    shuffle: bool,
    volume: f32,
    awake: bool,
    pause_on_disconnect: bool,
    qualities: Vec<String>,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Action {
    Load,
    Sync,
    Play,
    Pause,
    Seek,
    Timer,
    Configure,
    Stop,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Control {
    action: Action,
    revision: u64,
    sequence: u64,
    tracks: Option<Vec<QueueItem>>,
    index: Option<usize>,
    options: Option<Options>,
    autoplay: Option<bool>,
    position: Option<u64>,
    minutes: Option<u16>,
    #[serde(default)]
    invalidate: bool,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Event {
    Load {
        generation: u64,
        index: usize,
        revision: u64,
    },
    Failed {
        generation: u64,
    },
    Confirm {
        generation: u64,
    },
    State {
        snapshot: Value,
    },
    Stop {
        revision: u64,
        generation: u64,
    },
}

struct Bridge {
    handle: PluginHandle<Wry>,
    events: Channel<Value>,
    playback: Mutex<Playback>,
}

#[derive(Default)]
struct Playback {
    revision: u64,
    // Keep invalid entries in place so one damaged track cannot displace the selected song.
    queue: Vec<QueueEntry>,
    options: Option<Options>,
    index: usize,
    generation: u64,
    request: u64,
    current: Option<(String, ResolvedMusicUrl)>,
    load: Option<JoinHandle<()>>,
    artwork: Option<JoinHandle<()>>,
    warm: Option<JoinHandle<()>>,
    warm_revision: u64,
    predictions: Vec<ValidatedPlaybackRequest>,
    cache: VecDeque<(String, ResolvedMusicUrl)>,
    retried: bool,
}

fn key(item: &ValidatedPlaybackRequest) -> String {
    format!(
        "{}:{}:{}:{}",
        item.source.as_id(),
        item.track.id,
        item.track
            .playback
            .as_ref()
            .and_then(|v| v.hash.as_deref())
            .unwrap_or_default(),
        item.qualities.join(",")
    )
}

impl Playback {
    fn cancel(&mut self, app: &AppHandle) {
        if let Some(artwork) = self.artwork.take() {
            artwork.abort();
        }
        if let Some(load) = self.load.take() {
            load.abort();
        }
        if self.request > 0 {
            let _ = app.state::<PlaybackRuntime>().cancel_request(self.request);
        }
        self.request += 1;
    }

    fn cancel_prefetch(&mut self) {
        self.warm_revision += 1;
        if let Some(task) = self.warm.take() {
            task.abort();
        }
    }

    fn stop(&mut self, app: &AppHandle) {
        app.state::<PlaybackRuntime>().close_media_stream(None);
        self.cancel(app);
        self.cancel_prefetch();
        *self = Self {
            request: self.request,
            warm_revision: self.warm_revision,
            ..Self::default()
        };
    }

    fn cache(&mut self, id: String, mut resolved: ResolvedMusicUrl) {
        resolved.session_id.clear();
        self.cache.retain(|(entry, _)| *entry != id);
        self.cache.push_back((id, resolved));
        while self.cache.len() > 4 {
            self.cache.pop_front();
        }
    }

    fn prefetch(&mut self, app: &AppHandle) {
        self.cancel_prefetch();
        let revision = self.warm_revision;
        let mut targets = self.predictions.clone();
        if let Some(options) = &self.options {
            if options.shuffle {
                self.cache.clear();
                return;
            }
            let count = self.queue.len();
            if count > 1 && self.current.is_some() && self.index < count {
                if self.index + 1 < count || options.repeat == Repeat::All {
                    targets.extend(self.queue[(self.index + 1) % count].request.clone());
                }
                if self.index > 0 || options.repeat == Repeat::All {
                    targets.extend(self.queue[(self.index + count - 1) % count].request.clone());
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        targets.retain(|item| seen.insert(key(item)));
        self.cache.retain(|(id, _)| seen.contains(id));
        targets.retain(|item| !self.cache.iter().any(|(id, _)| *id == key(item)));
        if targets.is_empty() {
            return;
        }
        let app = app.clone();
        self.warm = Some(spawn(async move {
            let runtime = app.state::<PlaybackRuntime>();
            let storage = app.state::<AppStorage>();
            for item in targets {
                let id = key(&item);
                if let Ok(resolved) = prefetch_validated(&runtime, &storage, item).await {
                    let bridge = app.state::<Bridge>();
                    if let Ok(mut playback) = bridge.playback.lock() {
                        if playback.warm_revision != revision {
                            return;
                        }
                        playback.cache(id, resolved);
                    }
                }
            }
        }));
    }

    fn begin(&mut self, app: &AppHandle, generation: u64, index: usize) {
        app.state::<PlaybackRuntime>().close_media_stream(None);
        self.cancel(app);
        self.cancel_prefetch();
        if let Some((id, resolved)) = self.current.take()
            && !self.options.as_ref().is_some_and(|options| options.shuffle)
        {
            self.cache(id, resolved);
        }
        self.index = index;
        self.generation = generation;
        self.retried = false;
        let item = match self.queue[index].request.clone() {
            Ok(item) => item,
            Err(error) => return report_error(app.clone(), generation, error),
        };
        if let Some(cover) = self.queue[index].cover.clone() {
            let app = app.clone();
            self.artwork = Some(spawn(async move {
                if let Some(image) = load_search_cover(cover).await {
                    let _ = app
                        .state::<Bridge>()
                        .handle
                        .run_mobile_plugin_async::<()>(
                            "artwork",
                            json!({"generation": generation, "image": image}),
                        )
                        .await;
                }
            }));
        }
        let id = key(&item);
        let cached = self
            .cache
            .iter()
            .position(|(entry, _)| *entry == id)
            .and_then(|at| self.cache.remove(at))
            .map(|(_, resolved)| resolved);
        self.load = Some(spawn(prepare(
            app.clone(),
            generation,
            self.request,
            item,
            cached,
            None,
        )));
    }

    fn fallback(&mut self, app: &AppHandle, generation: u64) {
        if self.generation != generation {
            return;
        }
        let Some(item) = self
            .queue
            .get(self.index)
            .and_then(|entry| entry.request.as_ref().ok())
            .cloned()
        else {
            return;
        };
        let session = self
            .current
            .take()
            .map(|(_, resolved)| resolved.session_id)
            .filter(|id| !id.is_empty());
        if session.is_none() {
            if self.retried {
                report_error(app.clone(), generation, "音频解码失败，请重试".to_owned());
                return;
            }
            self.retried = true;
            self.request += 1;
        }
        self.load = Some(spawn(prepare(
            app.clone(),
            generation,
            self.request,
            item,
            None,
            session,
        )));
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("strmusic-playback")
        .js_init_script("window.__STRMUSIC_ANDROID__ = true;")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.stread.strmusic", "PlaybackPlugin")?;
            let target = app.clone();
            let events = Channel::new(move |body| {
                let event = body.deserialize::<Event>()?;
                handle_event(&target, event);
                Ok(())
            });
            app.manage(Bridge {
                handle,
                events,
                playback: Mutex::default(),
            });
            Ok(())
        })
        .build()
}

fn handle_event(app: &AppHandle, event: Event) {
    if let Event::State { snapshot } = event {
        let _ = app.emit_to("main", "android-playback", snapshot);
        return;
    }
    let bridge = app.state::<Bridge>();
    let Ok(mut player) = bridge.playback.lock() else {
        return;
    };
    match event {
        Event::Load {
            generation,
            index,
            revision,
        } if player.revision == revision
            && generation > player.generation
            && index < player.queue.len() =>
        {
            player.begin(app, generation, index);
        }
        Event::Confirm { generation } if player.generation == generation => {
            if let Some((_, current)) = &mut player.current {
                app.state::<PlaybackRuntime>()
                    .finish_resolution_session(&current.session_id);
                current.session_id.clear();
            }
        }
        Event::Failed { generation } => player.fallback(app, generation),
        Event::Stop {
            revision,
            generation,
        } if player.revision == revision && player.generation == generation => {
            player.stop(app);
        }
        _ => {}
    }
}

#[tauri::command]
pub async fn android_playback(app: AppHandle, request: Control) -> Result<(), String> {
    let bridge = app.state::<Bridge>();
    let Control {
        action,
        revision,
        sequence,
        tracks,
        index,
        mut options,
        autoplay,
        position,
        minutes,
        invalidate,
    } = request;
    if let Some(config) = &mut options {
        if !(0.0..=1.0).contains(&config.volume) {
            return Err("无效的音量".to_owned());
        }
        config.qualities = normalize_quality_priority(std::mem::take(&mut config.qualities))?;
    }
    let count = {
        let mut player = bridge.playback.lock().map_err(|_| "播放服务状态异常")?;
        match action {
            Action::Load | Action::Sync => {
                let config = options.as_ref().ok_or("缺少播放设置")?;
                let tracks = tracks.ok_or("缺少队列")?;
                let index = index.ok_or("缺少当前曲目")?;
                if tracks.len() > 5000 || index >= tracks.len() {
                    return Err("无效的播放队列".to_owned());
                }
                let queue = tracks
                    .into_iter()
                    .map(|item| item.into_entry(&config.qualities))
                    .collect();
                player.revision = revision;
                player.queue = queue;
                player.options = options.clone();
                player.index = index;
                if config.shuffle {
                    player.cache.clear();
                }
                if action == Action::Sync {
                    player.prefetch(&app);
                }
            }
            Action::Configure => {
                let config = options.as_ref().ok_or("缺少播放设置")?;
                player.options = options.clone();
                if invalidate {
                    player.cache.clear();
                    player.predictions.clear();
                    player.current = None;
                    player.cancel(&app);
                    for item in player
                        .queue
                        .iter_mut()
                        .filter_map(|entry| entry.request.as_mut().ok())
                    {
                        item.qualities.clone_from(&config.qualities);
                    }
                }
                player.prefetch(&app);
            }
            Action::Stop => player.stop(&app),
            Action::Seek if position.is_none_or(|ms| ms > 86_400_000) => {
                return Err("无效的播放进度".to_owned());
            }
            Action::Timer if minutes.is_none_or(|value| value > 720) => {
                return Err("定时关闭时长无效".to_owned());
            }
            _ => {}
        }
        player.queue.len()
    };
    bridge.handle.run_mobile_plugin_async::<()>("control", json!({
        "events": bridge.events, "action": action, "revision": revision, "sequence": sequence,
        "index": index, "count": count, "autoplay": autoplay, "options": options,
        "position": position, "minutes": minutes, "invalidate": invalidate,
    })).await.map_err(|error| format!("Android 播放服务调用失败：{error}"))
}

#[tauri::command]
pub fn android_predict(
    app: AppHandle,
    tracks: Vec<QueueItem>,
    qualities: Vec<String>,
) -> Result<(), String> {
    if tracks.len() > 2 {
        return Err("预热曲目过多".to_owned());
    }
    let qualities = normalize_quality_priority(qualities)?;
    let items = tracks
        .into_iter()
        .filter_map(|item| item.validate(&qualities).ok())
        .collect();
    let bridge = app.state::<Bridge>();
    let mut player = bridge.playback.lock().map_err(|_| "播放服务状态异常")?;
    player.predictions = items;
    player.prefetch(&app);
    Ok(())
}

fn report_error(app: AppHandle, generation: u64, error: String) {
    spawn(async move {
        let _ = app
            .state::<Bridge>()
            .handle
            .run_mobile_plugin_async::<()>(
                "deliver",
                json!({"generation":generation,"error":error}),
            )
            .await;
    });
}

async fn prepare(
    app: AppHandle,
    generation: u64,
    request: u64,
    item: ValidatedPlaybackRequest,
    cached: Option<ResolvedMusicUrl>,
    session: Option<String>,
) {
    let bridge = app.state::<Bridge>();
    let runtime = app.state::<PlaybackRuntime>();
    let storage = app.state::<AppStorage>();
    let track = &item.track;
    let _ = bridge.handle.run_mobile_plugin_async::<()>("deliver", json!({
        "generation":generation, "title":track.title, "artist":track.artist, "album":track.album, "duration":track.duration_seconds * 1000,
    })).await;
    let resolution = match (cached, session) {
        (Some(resolved), _) => Ok(resolved),
        (_, Some(session)) => next_candidate(&runtime, &session).await,
        _ => resolve_validated(&app, &runtime, &storage, item.clone(), Some(request)).await,
    };
    let resolved = match resolution {
        Ok(resolved) => resolved,
        Err(error) => return report_error(app.clone(), generation, error),
    };
    let token = resolved.media_url.rsplit('/').next().unwrap_or_default();
    let stream = {
        let Ok(mut player) = bridge.playback.lock() else {
            return;
        };
        if generation != player.generation || request != player.request {
            return;
        }
        player.current = Some((key(&item), resolved.clone()));
        player.prefetch(&app);
        runtime.media_stream(token)
    };
    let first = match &stream {
        Some(stream) => stream.read(RequestedRange::at(0), 4096).await.ok(),
        None => None,
    };
    let (id, size) = {
        let Ok(mut player) = bridge.playback.lock() else {
            return;
        };
        if generation != player.generation || request != player.request {
            return;
        }
        let (Some(stream), Some(first)) = (stream, first) else {
            player.fallback(&app, generation);
            return;
        };
        let size = if first.seekable { first.size } else { None };
        (super::android_reader::attach(stream), size)
    };
    let delivered = bridge
        .handle
        .run_mobile_plugin_async::<()>(
            "deliver",
            json!({
                "generation":generation, "streamId": id, "size":size,
                "sourceName":resolved.source_name, "quality":resolved.quality,
            }),
        )
        .await;
    if delivered.is_err() {
        super::android_reader::close(id);
        if let Ok(mut player) = bridge.playback.lock()
            && player.request == request
        {
            player.fallback(&app, generation);
        }
    }
}
