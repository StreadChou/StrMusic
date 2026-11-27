use super::{
    media::MediaRegistry,
    models::{
        ResolvedMusicUrl, RuntimeScriptInfo, RuntimeSourceCapability, SourceRuntimeBootstrap,
    },
};
use crate::{
    MusicSourceAdapter::models::SourceId,
    storage::{MusicSourceRuntimeConfig, validate_remote_url},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry,
    webview::NewWindowResponse,
};
use tokio::sync::{Mutex as AsyncMutex, mpsc, oneshot};

const SOURCE_RUNTIME_WINDOW_PREFIX: &str = "music-source-runtime";
const INIT_TIMEOUT: Duration = Duration::from_secs(12);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(40);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(50);
const WINDOW_RELEASE_TIMEOUT: Duration = Duration::from_secs(3);
const WINDOW_RELEASE_POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_RESOLUTION_SESSION_ID_CHARS: usize = 80;

pub type MusicResolutionResult = Result<ResolvedMusicUrl, String>;
pub type MusicResolutionReceiver = Arc<AsyncMutex<mpsc::Receiver<MusicResolutionResult>>>;

#[derive(Debug, Clone)]
enum RuntimePhase {
    Loading,
    Initializing,
    Ready,
    Failed(String),
}

struct ActiveRuntime {
    config: MusicSourceRuntimeConfig,
    window_label: String,
    window: Option<WebviewWindow<Wry>>,
    phase: RuntimePhase,
    started: bool,
    sources: BTreeMap<String, RuntimeSourceCapability>,
}

struct PendingResponse {
    status: bool,
    url: Option<String>,
    message: Option<String>,
}

struct PendingRequest {
    source_id: i64,
    sender: oneshot::Sender<PendingResponse>,
}

struct ResolutionSession {
    receiver: MusicResolutionReceiver,
    cancel: oneshot::Sender<()>,
}

#[derive(Default)]
struct ResolutionState {
    current: Option<(String, ResolutionSession)>,
    sequence: u64,
}

#[derive(Default)]
struct RuntimeState {
    active: HashMap<i64, ActiveRuntime>,
    pending: HashMap<String, PendingRequest>,
    request_sequence: u64,
    capabilities: HashMap<(i64, i64), BTreeMap<String, RuntimeSourceCapability>>,
}

#[derive(Default)]
pub struct PlaybackRuntime {
    state: Mutex<RuntimeState>,
    activation: Mutex<HashMap<i64, Arc<AsyncMutex<()>>>>,
    resolution: Mutex<ResolutionState>,
    media: MediaRegistry,
}

struct PendingRequestGuard<'a> {
    state: &'a Mutex<RuntimeState>,
    request_id: String,
}

impl Drop for PendingRequestGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.pending.remove(&self.request_id);
        }
    }
}

impl PlaybackRuntime {
    pub async fn ensure_ready(
        &self,
        app: &AppHandle,
        config: MusicSourceRuntimeConfig,
    ) -> Result<(), String> {
        let activation = self.source_activation(config.id)?;
        let _activation = activation.lock().await;
        let should_wait = {
            let state = self.lock()?;
            match state.active.get(&config.id) {
                Some(active) if active.config.updated_at == config.updated_at => {
                    match &active.phase {
                        RuntimePhase::Ready => return Ok(()),
                        RuntimePhase::Failed(message) => {
                            return Err(format!(
                                "音乐源「{}」初始化失败：{message}",
                                active.config.name
                            ));
                        }
                        RuntimePhase::Loading | RuntimePhase::Initializing => true,
                    }
                }
                _ => false,
            }
        };
        if should_wait {
            let result = self.wait_until_ready(config.id, config.updated_at).await;
            if result.is_err() {
                let _ = self.destroy_source(app, config.id).await;
            }
            return result;
        }

        self.destroy_source(app, config.id).await?;
        let window_label = runtime_window_label(config.id);
        {
            let mut state = self.lock()?;
            state.active.insert(
                config.id,
                ActiveRuntime {
                    config: config.clone(),
                    window_label: window_label.clone(),
                    window: None,
                    phase: RuntimePhase::Loading,
                    started: false,
                    sources: BTreeMap::new(),
                },
            );
        }
        let navigation_app = app.clone();
        let build = WebviewWindowBuilder::new(
            app,
            &window_label,
            WebviewUrl::App("source-runtime.html".into()),
        )
        .title("StrMusic Music Source Runtime")
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .closable(true)
        .decorations(false)
        .shadow(false)
        .devtools(false)
        .on_navigation(is_runtime_url)
        .on_new_window(|_, _| {
            let _ = navigation_app;
            NewWindowResponse::<Wry>::Deny
        })
        .build();
        let window = match build {
            Ok(window) => window,
            Err(error) => {
                let _ = self.destroy_source(app, config.id).await;
                return Err(format!("无法启动音乐源运行时：{error}"));
            }
        };
        {
            let mut state = self.lock()?;
            let Some(active) = state.active.get_mut(&config.id) else {
                drop(state);
                let _ = window.destroy();
                return Err("音乐源运行时已被重置".to_owned());
            };
            if active.config.updated_at != config.updated_at {
                drop(state);
                let _ = window.destroy();
                return Err("音乐源运行时已被切换".to_owned());
            }
            active.window = Some(window);
        }
        let result = self.wait_until_ready(config.id, config.updated_at).await;
        if result.is_err() {
            let _ = self.destroy_source(app, config.id).await;
        }
        result
    }

    pub fn bootstrap(&self, webview_label: &str) -> Result<SourceRuntimeBootstrap, String> {
        let mut state = self.lock()?;
        let active = active_by_label_mut(&mut state, webview_label)
            .ok_or_else(|| "音乐源运行时尚未启动".to_owned())?;
        active.phase = RuntimePhase::Initializing;
        Ok(SourceRuntimeBootstrap {
            source: RuntimeScriptInfo {
                id: active.config.id.to_string(),
                name: active.config.name.clone(),
                description: active.config.description.clone(),
                author: active.config.author.clone(),
                version: active.config.version.clone(),
                homepage: active.config.homepage.clone(),
            },
        })
    }

    pub fn start(&self, webview_label: &str) -> Result<(), String> {
        let (window, script) = {
            let mut state = self.lock()?;
            let active = active_by_label_mut(&mut state, webview_label)
                .ok_or_else(|| "音乐源运行时尚未启动".to_owned())?;
            if active.started {
                return Err("音乐源脚本已经启动".to_owned());
            }
            if !matches!(active.phase, RuntimePhase::Initializing) {
                return Err("音乐源运行时尚未准备好".to_owned());
            }
            let window = active
                .window
                .clone()
                .ok_or_else(|| "音乐源运行时窗口不可用".to_owned())?;
            active.started = true;
            (window, active.config.script.clone())
        };
        window
            .eval(format!("{script}\n//# sourceURL=strmusic-user-source.js"))
            .map_err(|error| {
                let message = format!("无法执行音乐源脚本：{error}");
                self.failed(
                    webview_label,
                    Some("音乐源脚本执行失败，请检查脚本内容".to_owned()),
                );
                message
            })
    }

    pub fn inited(
        &self,
        webview_label: &str,
        status: bool,
        message: Option<String>,
        sources: Option<BTreeMap<String, RuntimeSourceCapability>>,
    ) -> Result<(), String> {
        let mut state = self.lock()?;
        let active = active_by_label_mut(&mut state, webview_label)
            .ok_or_else(|| "音乐源运行时尚未启动".to_owned())?;
        if !status {
            active.phase = RuntimePhase::Failed(sanitize_error(
                message.as_deref().unwrap_or("脚本未返回初始化结果"),
            ));
            return Ok(());
        }
        let sources = sources.unwrap_or_default();
        let supported = normalize_sources(sources);
        if supported.is_empty() {
            active.phase = RuntimePhase::Failed("脚本没有声明可用的音乐平台".to_owned());
            return Ok(());
        }
        let capability_key = (active.config.id, active.config.updated_at);
        active.sources = supported.clone();
        active.phase = RuntimePhase::Ready;
        state.capabilities.insert(capability_key, supported);
        Ok(())
    }

    pub fn failed(&self, webview_label: &str, message: Option<String>) {
        if let Ok(mut state) = self.state.lock()
            && let Some(active) = active_by_label_mut(&mut state, webview_label)
            && !matches!(active.phase, RuntimePhase::Ready)
        {
            active.phase = RuntimePhase::Failed(sanitize_error(
                message.as_deref().unwrap_or("音乐源脚本执行失败"),
            ));
        }
    }

    pub fn complete_response(
        &self,
        webview_label: &str,
        request_id: String,
        status: bool,
        url: Option<String>,
        message: Option<String>,
    ) -> Result<(), String> {
        if request_id.len() > 80 {
            return Err("音乐源响应编号无效".to_owned());
        }
        let mut state = self.lock()?;
        let source_id = active_by_label(&state, webview_label)
            .map(|active| active.config.id)
            .ok_or_else(|| "音乐源运行时调用来源无效".to_owned())?;
        let pending = state
            .pending
            .get(&request_id)
            .ok_or_else(|| "音乐源响应已过期".to_owned())?;
        if pending.source_id != source_id {
            return Err("音乐源响应与请求来源不匹配".to_owned());
        }
        let pending = state
            .pending
            .remove(&request_id)
            .ok_or_else(|| "音乐源响应已过期".to_owned())?;
        let _ = pending.sender.send(PendingResponse {
            status,
            url,
            message,
        });
        Ok(())
    }

    pub fn is_runtime_window(&self, webview_label: &str) -> bool {
        self.lock()
            .is_ok_and(|state| active_by_label(&state, webview_label).is_some())
    }

    pub fn start_resolution_session(
        &self,
        receiver: MusicResolutionReceiver,
        cancel: oneshot::Sender<()>,
    ) -> Result<String, String> {
        let mut state = self
            .resolution
            .lock()
            .map_err(|_| "播放解析会话状态已损坏".to_owned())?;
        if let Some((_, previous)) = state.current.take() {
            let _ = previous.cancel.send(());
        }
        state.sequence = state.sequence.wrapping_add(1);
        let session_id = format!("resolution-{:x}-{}", timestamp_millis(), state.sequence);
        state.current = Some((session_id.clone(), ResolutionSession { receiver, cancel }));
        Ok(session_id)
    }

    pub fn resolution_receiver(&self, session_id: &str) -> Result<MusicResolutionReceiver, String> {
        validate_resolution_session_id(session_id)?;
        let state = self
            .resolution
            .lock()
            .map_err(|_| "播放解析会话状态已损坏".to_owned())?;
        state
            .current
            .as_ref()
            .filter(|(current_id, _)| current_id == session_id)
            .map(|(_, session)| session.receiver.clone())
            .ok_or_else(|| "播放解析会话已过期，请重新解析当前歌曲".to_owned())
    }

    pub fn cancel_resolution_session(&self, session_id: &str) -> Result<(), String> {
        let mut state = self
            .resolution
            .lock()
            .map_err(|_| "播放解析会话状态已损坏".to_owned())?;
        if state
            .current
            .as_ref()
            .is_some_and(|(current_id, _)| current_id == session_id)
            && let Some((_, session)) = state.current.take()
        {
            let _ = session.cancel.send(());
        }
        Ok(())
    }

    pub fn finish_resolution_session(&self, session_id: &str) {
        if let Ok(mut state) = self.resolution.lock()
            && state
                .current
                .as_ref()
                .is_some_and(|(current_id, _)| current_id == session_id)
            && let Some((_, session)) = state.current.take()
        {
            let _ = session.cancel.send(());
        }
    }

    pub async fn supported_qualities(
        &self,
        source: SourceId,
        source_id: i64,
        updated_at: i64,
    ) -> Result<Vec<String>, String> {
        self.wait_until_ready(source_id, updated_at).await?;
        let state = self.lock()?;
        let active = state
            .active
            .get(&source_id)
            .filter(|active| active.config.updated_at == updated_at)
            .ok_or_else(|| "音乐源运行时已被切换".to_owned())?;
        let capability = active
            .sources
            .get(source.as_id())
            .ok_or_else(|| format!("音乐源「{}」不支持当前平台", active.config.name))?;
        if capability.kind != "music" || !capability.actions.iter().any(|item| item == "musicUrl") {
            return Err(format!(
                "音乐源「{}」未声明 musicUrl 能力",
                active.config.name
            ));
        }
        Ok(capability.qualitys.clone())
    }

    pub fn cached_supports(
        &self,
        source: SourceId,
        source_id: i64,
        updated_at: i64,
    ) -> Result<Option<bool>, String> {
        let state = self.lock()?;
        Ok(state
            .capabilities
            .get(&(source_id, updated_at))
            .map(|sources| sources.contains_key(source.as_id())))
    }

    pub async fn resolve(
        &self,
        source: SourceId,
        source_id: i64,
        updated_at: i64,
        music_info: Value,
        quality: &str,
    ) -> Result<String, String> {
        let (window, request_id, receiver) = {
            let mut state = self.lock()?;
            let active = state
                .active
                .get(&source_id)
                .filter(|active| active.config.updated_at == updated_at)
                .ok_or_else(|| "音乐源运行时已被切换".to_owned())?;
            if !matches!(active.phase, RuntimePhase::Ready) {
                return Err("音乐源尚未初始化完成".to_owned());
            }
            let window = active
                .window
                .clone()
                .ok_or_else(|| "音乐源运行时窗口不可用".to_owned())?;
            state.request_sequence = state.request_sequence.wrapping_add(1);
            let request_id = format!("{:x}-{}", timestamp_millis(), state.request_sequence);
            let (sender, receiver) = oneshot::channel();
            state
                .pending
                .insert(request_id.clone(), PendingRequest { source_id, sender });
            (window, request_id, receiver)
        };
        let _guard = PendingRequestGuard {
            state: &self.state,
            request_id: request_id.clone(),
        };
        let payload = json!({
            "requestId": request_id,
            "source": source.as_id(),
            "action": "musicUrl",
            "info": {
                "type": quality,
                "musicInfo": music_info,
            },
        });
        let script = format!(
            "window.__strmusicDispatchRequest({});",
            serde_json::to_string(&payload).map_err(|_| "无法序列化音乐源请求".to_owned())?
        );
        if let Err(error) = window.eval(script) {
            return Err(format!("无法向音乐源发送请求：{error}"));
        }
        let response = match tokio::time::timeout(RESPONSE_TIMEOUT, receiver).await {
            Ok(Ok(response)) => response,
            Ok(Err(_)) => return Err("音乐源运行时已停止响应".to_owned()),
            Err(_) => return Err("音乐源解析播放地址超时".to_owned()),
        };
        if !response.status {
            return Err(sanitize_error(
                response
                    .message
                    .as_deref()
                    .unwrap_or("音乐源未返回播放地址"),
            ));
        }
        let url = response
            .url
            .ok_or_else(|| "音乐源未返回播放地址".to_owned())?;
        validate_remote_url(&url)
            .map(|url| url.to_string())
            .map_err(|error| format!("音乐源返回的播放地址无效：{error}"))
    }

    pub fn register_media_url(&self, url: &str) -> Result<String, String> {
        self.media.register(url)
    }

    pub fn media_target(&self, token: &str) -> Option<String> {
        self.media.target(token)
    }

    async fn wait_until_ready(&self, source_id: i64, updated_at: i64) -> Result<(), String> {
        let deadline = tokio::time::Instant::now() + INIT_TIMEOUT;
        loop {
            {
                let state = self.lock()?;
                let active = state
                    .active
                    .get(&source_id)
                    .filter(|active| active.config.updated_at == updated_at)
                    .ok_or_else(|| "音乐源运行时已被切换".to_owned())?;
                match &active.phase {
                    RuntimePhase::Ready => return Ok(()),
                    RuntimePhase::Failed(message) => {
                        return Err(format!(
                            "音乐源「{}」初始化失败：{message}",
                            active.config.name
                        ));
                    }
                    RuntimePhase::Loading | RuntimePhase::Initializing => {}
                }
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("音乐源初始化超时，请检查脚本内容".to_owned());
            }
            tokio::time::sleep(READY_POLL_INTERVAL).await;
        }
    }

    async fn destroy_source(&self, app: &AppHandle, source_id: i64) -> Result<(), String> {
        let (window_label, window) = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return Err("音乐源运行时状态已损坏".to_owned()),
            };
            state
                .pending
                .retain(|_, pending| pending.source_id != source_id);
            let active = state.active.remove(&source_id);
            (
                active.as_ref().map_or_else(
                    || runtime_window_label(source_id),
                    |active| active.window_label.clone(),
                ),
                active.and_then(|active| active.window),
            )
        };
        let window = window.or_else(|| app.get_webview_window(&window_label));
        if let Some(window) = window
            && let Err(error) = window.destroy()
            && app.get_webview_window(&window_label).is_some()
        {
            return Err(format!("无法停止音乐源运行时：{error}"));
        }
        // Tauri processes window destruction on the event loop, so the label is not
        // reusable until the runtime window has actually disappeared from the manager.
        let deadline = tokio::time::Instant::now() + WINDOW_RELEASE_TIMEOUT;
        while app.get_webview_window(&window_label).is_some() {
            if tokio::time::Instant::now() >= deadline {
                return Err("音乐源运行时未能及时释放，请稍后重试".to_owned());
            }
            tokio::time::sleep(WINDOW_RELEASE_POLL_INTERVAL).await;
        }
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, RuntimeState>, String> {
        self.state
            .lock()
            .map_err(|_| "音乐源运行时状态已损坏".to_owned())
    }

    fn source_activation(&self, source_id: i64) -> Result<Arc<AsyncMutex<()>>, String> {
        let mut activation = self
            .activation
            .lock()
            .map_err(|_| "音乐源运行时激活锁已损坏".to_owned())?;
        Ok(activation
            .entry(source_id)
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone())
    }
}

fn active_by_label<'a>(state: &'a RuntimeState, webview_label: &str) -> Option<&'a ActiveRuntime> {
    state
        .active
        .values()
        .find(|active| active.window_label == webview_label)
}

fn active_by_label_mut<'a>(
    state: &'a mut RuntimeState,
    webview_label: &str,
) -> Option<&'a mut ActiveRuntime> {
    state
        .active
        .values_mut()
        .find(|active| active.window_label == webview_label)
}

fn runtime_window_label(source_id: i64) -> String {
    format!("{SOURCE_RUNTIME_WINDOW_PREFIX}-{source_id}")
}

fn validate_resolution_session_id(session_id: &str) -> Result<(), String> {
    if session_id.is_empty()
        || session_id.len() > MAX_RESOLUTION_SESSION_ID_CHARS
        || !session_id.starts_with("resolution-")
    {
        return Err("播放解析会话编号无效".to_owned());
    }
    Ok(())
}

fn normalize_sources(
    sources: BTreeMap<String, RuntimeSourceCapability>,
) -> BTreeMap<String, RuntimeSourceCapability> {
    sources
        .into_iter()
        .filter(|(source, capability)| {
            matches!(source.as_str(), "kw" | "kg" | "tx" | "wy" | "mg")
                && capability.kind == "music"
                && capability.actions.iter().any(|action| action == "musicUrl")
                && capability.qualitys.iter().any(|quality| {
                    matches!(quality.as_str(), "128k" | "320k" | "flac" | "flac24bit")
                })
        })
        .collect()
}

fn sanitize_error(message: &str) -> String {
    message
        .chars()
        .filter(|character| !character.is_control() || *character == '\n')
        .take(500)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn is_runtime_url(url: &tauri::Url) -> bool {
    if url.path() != "/source-runtime.html" {
        return false;
    }
    if url.scheme() == "tauri" {
        return true;
    }
    if matches!(url.host_str(), Some("tauri.localhost")) {
        return true;
    }
    cfg!(debug_assertions)
        && matches!(
            (url.scheme(), url.host_str()),
            ("http", Some("localhost")) | ("http", Some("127.0.0.1"))
        )
}

fn timestamp_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_runtime(source_id: i64) -> ActiveRuntime {
        ActiveRuntime {
            config: MusicSourceRuntimeConfig {
                id: source_id,
                name: format!("source-{source_id}"),
                description: String::new(),
                author: String::new(),
                version: "1.0.0".to_owned(),
                homepage: String::new(),
                updated_at: 100,
                script: String::new(),
            },
            window_label: runtime_window_label(source_id),
            window: None,
            phase: RuntimePhase::Ready,
            started: true,
            sources: BTreeMap::new(),
        }
    }

    #[test]
    fn filters_invalid_runtime_capabilities() {
        let sources = BTreeMap::from([
            (
                "kw".to_owned(),
                RuntimeSourceCapability {
                    kind: "music".to_owned(),
                    actions: vec!["musicUrl".to_owned()],
                    qualitys: vec!["320k".to_owned()],
                },
            ),
            (
                "unknown".to_owned(),
                RuntimeSourceCapability {
                    kind: "music".to_owned(),
                    actions: vec!["musicUrl".to_owned()],
                    qualitys: vec!["320k".to_owned()],
                },
            ),
            (
                "kg".to_owned(),
                RuntimeSourceCapability {
                    kind: "music".to_owned(),
                    actions: vec!["lyric".to_owned()],
                    qualitys: vec!["320k".to_owned()],
                },
            ),
        ]);
        let sources = normalize_sources(sources);
        assert_eq!(sources.len(), 1);
        assert!(sources.contains_key("kw"));
    }

    #[test]
    fn only_allows_the_runtime_page() {
        let runtime =
            tauri::Url::parse("tauri://localhost/source-runtime.html").expect("runtime URL");
        let other = tauri::Url::parse("tauri://localhost/index.html").expect("other URL");
        assert!(is_runtime_url(&runtime));
        assert!(!is_runtime_url(&other));
    }

    #[test]
    fn runtime_windows_are_scoped_per_source() {
        assert_eq!(runtime_window_label(7), "music-source-runtime-7");
        assert_ne!(runtime_window_label(7), runtime_window_label(8));
    }

    #[test]
    fn only_one_resolution_session_is_retained() {
        let runtime = PlaybackRuntime::default();
        let (_first_sender, first_receiver) = mpsc::channel(1);
        let first_receiver = Arc::new(AsyncMutex::new(first_receiver));
        let (first_cancel, mut first_cancelled) = oneshot::channel();
        let first_id = runtime
            .start_resolution_session(first_receiver, first_cancel)
            .expect("start first session");

        let (_second_sender, second_receiver) = mpsc::channel(1);
        let second_receiver = Arc::new(AsyncMutex::new(second_receiver));
        let (second_cancel, _second_cancelled) = oneshot::channel();
        let second_id = runtime
            .start_resolution_session(second_receiver, second_cancel)
            .expect("start second session");

        assert_ne!(first_id, second_id);
        assert_eq!(first_cancelled.try_recv(), Ok(()));
        assert!(runtime.resolution_receiver(&first_id).is_err());
        assert!(runtime.resolution_receiver(&second_id).is_ok());
    }

    #[test]
    fn cancelling_a_resolution_session_releases_it() {
        let runtime = PlaybackRuntime::default();
        let (_sender, receiver) = mpsc::channel(1);
        let receiver = Arc::new(AsyncMutex::new(receiver));
        let (cancel, mut cancelled) = oneshot::channel();
        let session_id = runtime
            .start_resolution_session(receiver, cancel)
            .expect("start session");

        runtime
            .cancel_resolution_session(&session_id)
            .expect("cancel session");

        assert_eq!(cancelled.try_recv(), Ok(()));
        assert!(runtime.resolution_receiver(&session_id).is_err());
    }

    #[test]
    fn finishing_a_resolution_session_wakes_its_worker() {
        let runtime = PlaybackRuntime::default();
        let (_sender, receiver) = mpsc::channel(1);
        let receiver = Arc::new(AsyncMutex::new(receiver));
        let (cancel, mut cancelled) = oneshot::channel();
        let session_id = runtime
            .start_resolution_session(receiver, cancel)
            .expect("start session");

        runtime.finish_resolution_session(&session_id);

        assert_eq!(cancelled.try_recv(), Ok(()));
        assert!(runtime.resolution_receiver(&session_id).is_err());
    }

    #[test]
    fn rejects_invalid_resolution_session_ids() {
        let runtime = PlaybackRuntime::default();
        assert!(runtime.resolution_receiver("").is_err());
        assert!(runtime.resolution_receiver("not-a-session").is_err());
        assert!(
            runtime
                .resolution_receiver(&format!("resolution-{}", "x".repeat(100)))
                .is_err()
        );
    }

    #[test]
    fn pending_responses_are_bound_to_their_source() {
        let runtime = PlaybackRuntime::default();
        let (sender, mut receiver) = oneshot::channel();
        {
            let mut state = runtime.state.lock().expect("runtime state");
            state.active.insert(1, active_runtime(1));
            state.active.insert(2, active_runtime(2));
            state.pending.insert(
                "request-1".to_owned(),
                PendingRequest {
                    source_id: 1,
                    sender,
                },
            );
        }

        let error = runtime
            .complete_response(
                &runtime_window_label(2),
                "request-1".to_owned(),
                true,
                Some("https://example.com/audio.mp3".to_owned()),
                None,
            )
            .expect_err("另一个音乐源不能完成请求");
        assert!(error.contains("不匹配"));
        assert!(
            runtime
                .state
                .lock()
                .expect("runtime state")
                .pending
                .contains_key("request-1")
        );

        runtime
            .complete_response(
                &runtime_window_label(1),
                "request-1".to_owned(),
                true,
                Some("https://example.com/audio.mp3".to_owned()),
                None,
            )
            .expect("原音乐源可以完成请求");
        assert!(receiver.try_recv().expect("pending response").status);
    }

    #[test]
    fn dropping_a_request_clears_its_pending_sender() {
        let runtime = PlaybackRuntime::default();
        let (sender, _receiver) = oneshot::channel();
        runtime.state.lock().expect("runtime state").pending.insert(
            "request-2".to_owned(),
            PendingRequest {
                source_id: 1,
                sender,
            },
        );

        {
            let _guard = PendingRequestGuard {
                state: &runtime.state,
                request_id: "request-2".to_owned(),
            };
        }

        assert!(
            !runtime
                .state
                .lock()
                .expect("runtime state")
                .pending
                .contains_key("request-2")
        );
    }

    #[test]
    fn capability_cache_is_scoped_to_source_version_and_platform() {
        let runtime = PlaybackRuntime::default();
        runtime
            .state
            .lock()
            .expect("runtime state")
            .capabilities
            .insert(
                (7, 100),
                BTreeMap::from([(
                    "wy".to_owned(),
                    RuntimeSourceCapability {
                        kind: "music".to_owned(),
                        actions: vec!["musicUrl".to_owned()],
                        qualitys: vec!["320k".to_owned()],
                    },
                )]),
            );
        assert_eq!(
            runtime
                .cached_supports(SourceId::Netease, 7, 100)
                .expect("cached capability"),
            Some(true)
        );
        assert_eq!(
            runtime
                .cached_supports(SourceId::Qq, 7, 100)
                .expect("cached capability"),
            Some(false)
        );
        assert_eq!(
            runtime
                .cached_supports(SourceId::Netease, 7, 101)
                .expect("cached capability"),
            None
        );
    }
}
