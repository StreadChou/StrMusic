use super::{
    media::MediaRegistry,
    models::{RuntimeScriptInfo, RuntimeSourceCapability, SourceRuntimeBootstrap},
};
use crate::{
    MusicSourceAdapter::models::SourceId,
    storage::{MusicSourceRuntimeConfig, validate_remote_url},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Mutex,
    time::Duration,
};
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry,
    webview::NewWindowResponse,
};
use tokio::sync::{Mutex as AsyncMutex, oneshot};

pub const SOURCE_RUNTIME_WINDOW: &str = "music-source-runtime";
const INIT_TIMEOUT: Duration = Duration::from_secs(12);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(40);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(50);
const WINDOW_RELEASE_TIMEOUT: Duration = Duration::from_secs(3);
const WINDOW_RELEASE_POLL_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Debug, Clone)]
enum RuntimePhase {
    Loading,
    Initializing,
    Ready,
    Failed(String),
}

struct ActiveRuntime {
    config: MusicSourceRuntimeConfig,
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

#[derive(Default)]
struct RuntimeState {
    active: Option<ActiveRuntime>,
    pending: HashMap<String, oneshot::Sender<PendingResponse>>,
    request_sequence: u64,
    capabilities: HashMap<(i64, i64), BTreeMap<String, RuntimeSourceCapability>>,
}

#[derive(Default)]
pub struct PlaybackRuntime {
    state: Mutex<RuntimeState>,
    activation: AsyncMutex<()>,
    media: MediaRegistry,
}

impl PlaybackRuntime {
    pub async fn ensure_ready(
        &self,
        app: &AppHandle,
        config: MusicSourceRuntimeConfig,
    ) -> Result<(), String> {
        let _activation = self.activation.lock().await;
        let should_wait = {
            let state = self.lock()?;
            match state.active.as_ref() {
                Some(active)
                    if active.config.id == config.id
                        && active.config.updated_at == config.updated_at =>
                {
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
            return self.wait_until_ready(config.id, config.updated_at).await;
        }

        self.destroy_active(app).await?;
        {
            let mut state = self.lock()?;
            state.active = Some(ActiveRuntime {
                config: config.clone(),
                window: None,
                phase: RuntimePhase::Loading,
                started: false,
                sources: BTreeMap::new(),
            });
        }
        let navigation_app = app.clone();
        let build = WebviewWindowBuilder::new(
            app,
            SOURCE_RUNTIME_WINDOW,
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
                self.clear_active(config.id, config.updated_at);
                return Err(format!("无法启动音乐源运行时：{error}"));
            }
        };
        {
            let mut state = self.lock()?;
            let Some(active) = state.active.as_mut() else {
                drop(state);
                let _ = window.destroy();
                return Err("音乐源运行时已被重置".to_owned());
            };
            if active.config.id != config.id || active.config.updated_at != config.updated_at {
                drop(state);
                let _ = window.destroy();
                return Err("音乐源运行时已被切换".to_owned());
            }
            active.window = Some(window);
        }
        let result = self.wait_until_ready(config.id, config.updated_at).await;
        if result.is_err() {
            let _ = self.destroy_active(app).await;
        }
        result
    }

    pub fn bootstrap(&self, webview_label: &str) -> Result<SourceRuntimeBootstrap, String> {
        if webview_label != SOURCE_RUNTIME_WINDOW {
            return Err("音乐源运行时调用来源无效".to_owned());
        }
        let mut state = self.lock()?;
        let active = state
            .active
            .as_mut()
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
        if webview_label != SOURCE_RUNTIME_WINDOW {
            return Err("音乐源运行时调用来源无效".to_owned());
        }
        let (window, script) = {
            let mut state = self.lock()?;
            let active = state
                .active
                .as_mut()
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
        if webview_label != SOURCE_RUNTIME_WINDOW {
            return Err("音乐源运行时调用来源无效".to_owned());
        }
        let mut state = self.lock()?;
        let active = state
            .active
            .as_mut()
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
        if webview_label != SOURCE_RUNTIME_WINDOW {
            return;
        }
        if let Ok(mut state) = self.state.lock()
            && let Some(active) = state.active.as_mut()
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
        if webview_label != SOURCE_RUNTIME_WINDOW {
            return Err("音乐源运行时调用来源无效".to_owned());
        }
        if request_id.len() > 80 {
            return Err("音乐源响应编号无效".to_owned());
        }
        let sender = self
            .lock()?
            .pending
            .remove(&request_id)
            .ok_or_else(|| "音乐源响应已过期".to_owned())?;
        let _ = sender.send(PendingResponse {
            status,
            url,
            message,
        });
        Ok(())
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
            .as_ref()
            .filter(|active| {
                active.config.id == source_id && active.config.updated_at == updated_at
            })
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
                .as_ref()
                .filter(|active| {
                    active.config.id == source_id && active.config.updated_at == updated_at
                })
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
            state.pending.insert(request_id.clone(), sender);
            (window, request_id, receiver)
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
            self.lock()?.pending.remove(&request_id);
            return Err(format!("无法向音乐源发送请求：{error}"));
        }
        let response = match tokio::time::timeout(RESPONSE_TIMEOUT, receiver).await {
            Ok(Ok(response)) => response,
            Ok(Err(_)) => return Err("音乐源运行时已停止响应".to_owned()),
            Err(_) => {
                self.lock()?.pending.remove(&request_id);
                return Err("音乐源解析播放地址超时".to_owned());
            }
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
                    .as_ref()
                    .filter(|active| {
                        active.config.id == source_id && active.config.updated_at == updated_at
                    })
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

    fn clear_active(&self, source_id: i64, updated_at: i64) {
        if let Ok(mut state) = self.state.lock()
            && state.active.as_ref().is_some_and(|active| {
                active.config.id == source_id && active.config.updated_at == updated_at
            })
        {
            state.active = None;
        }
    }

    async fn destroy_active(&self, app: &AppHandle) -> Result<(), String> {
        let window = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return Err("音乐源运行时状态已损坏".to_owned()),
            };
            let window = state.active.take().and_then(|active| active.window);
            state.pending.clear();
            window
        };
        let window = window.or_else(|| app.get_webview_window(SOURCE_RUNTIME_WINDOW));
        if let Some(window) = window
            && let Err(error) = window.destroy()
            && app.get_webview_window(SOURCE_RUNTIME_WINDOW).is_some()
        {
            return Err(format!("无法停止音乐源运行时：{error}"));
        }
        // Tauri processes window destruction on the event loop, so the label is not
        // reusable until the runtime window has actually disappeared from the manager.
        let deadline = tokio::time::Instant::now() + WINDOW_RELEASE_TIMEOUT;
        while app.get_webview_window(SOURCE_RUNTIME_WINDOW).is_some() {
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
