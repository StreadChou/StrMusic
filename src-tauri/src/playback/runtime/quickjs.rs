use super::super::{
    media::MediaRegistry,
    models::{
        ResolvedMusicUrl, RuntimeSourceCapability, SourceRuntimeFailureRequest,
        SourceRuntimeInitRequest, SourceRuntimeResponseRequest,
    },
    network::{self, SourceHttpRequest, SourceHttpResponse},
};
use crate::storage::{MusicSourceRuntimeConfig, validate_remote_url};
use aes::{
    Aes128,
    cipher::{
        BlockEncryptMut, KeyInit, KeyIvInit,
        block_padding::{NoPadding, Pkcs7},
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use cbc::Encryptor as CbcEncryptor;
use ecb::Encryptor as EcbEncryptor;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Runtime, Value,
    context::EvalOptions,
};
use rsa::{BigUint, RsaPublicKey, pkcs8::DecodePublicKey, traits::PublicKeyParts};
use serde::Deserialize;
use serde_json::{Value as JsonValue, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::{Read, Write},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::async_runtime::{JoinHandle, spawn};
use tokio::sync::{Mutex as AsyncMutex, mpsc, oneshot};

const INIT_TIMEOUT: Duration = Duration::from_secs(12);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(40);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(50);
const MAX_RESOLUTION_SESSION_ID_CHARS: usize = 80;
const MAX_NATIVE_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;
const MAX_CONCURRENT_HTTP_REQUESTS: usize = 32;
const NATIVE_EVENT_QUEUE_CAPACITY: usize = 256;
const MAX_TIMER_DELAY_MS: u64 = 24 * 60 * 60 * 1000;
const EVAL_TIMEOUT: Duration = Duration::from_secs(20);
const QUICKJS_MEMORY_LIMIT: usize = 128 * 1024 * 1024;
const QUICKJS_STACK_LIMIT: usize = 2 * 1024 * 1024;
const MAX_CRYPTO_INPUT_BYTES: usize = 2 * 1024 * 1024;
const MAX_ZLIB_INPUT_BYTES: usize = 8 * 1024 * 1024;
const MAX_ZLIB_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

#[cfg(desktop)]
const RUNTIME_ENV: &str = "desktop";
#[cfg(mobile)]
const RUNTIME_ENV: &str = "mobile";

pub type MusicResolutionResult = Result<ResolvedMusicUrl, String>;
pub type MusicResolutionReceiver = Arc<AsyncMutex<mpsc::Receiver<MusicResolutionResult>>>;

#[derive(Debug, Clone)]
enum RuntimePhase {
    Loading,
    Ready,
    Failed(String),
}

struct ActiveRuntime {
    runtime_id: u64,
    config: MusicSourceRuntimeConfig,
    phase: RuntimePhase,
    sources: BTreeMap<String, RuntimeSourceCapability>,
    handle: Option<QuickJsHandle>,
}

impl Drop for ActiveRuntime {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.shutdown();
        }
    }
}

struct PendingResponse {
    status: bool,
    url: Option<String>,
    message: Option<String>,
}

struct PendingRequest {
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
    sender: oneshot::Sender<PendingResponse>,
}

struct ResolutionSession {
    request_id: Option<u64>,
    receiver: MusicResolutionReceiver,
    cancel: oneshot::Sender<()>,
}

#[derive(Default)]
struct ResolutionState {
    current: Option<(String, ResolutionSession)>,
    sequence: u64,
    latest_request: u64,
}

#[derive(Default)]
struct RuntimeState {
    active: HashMap<i64, ActiveRuntime>,
    pending: HashMap<String, PendingRequest>,
    request_sequence: u64,
    runtime_sequence: u64,
    capabilities: HashMap<(i64, i64), BTreeMap<String, RuntimeSourceCapability>>,
}

#[derive(Default)]
pub struct PlaybackRuntime {
    state: Arc<Mutex<RuntimeState>>,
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

#[derive(Clone)]
struct QuickJsHandle {
    commands: mpsc::UnboundedSender<JsCommand>,
}

impl QuickJsHandle {
    fn start(&self) -> Result<(), String> {
        self.send(JsCommand::Start)
    }

    fn shutdown(&self) {
        let _ = self.commands.send(JsCommand::Shutdown);
    }

    fn dispatch(&self, payload: JsonValue) -> Result<(), String> {
        self.send(JsCommand::Dispatch { payload })
    }

    fn send(&self, command: JsCommand) -> Result<(), String> {
        self.commands
            .send(command)
            .map_err(|_| "音乐源运行线程已停止响应".to_owned())
    }
}

enum JsCommand {
    Start,
    Dispatch {
        payload: JsonValue,
    },
    HttpResponse {
        request_id: String,
        response: Result<SourceHttpResponse, String>,
    },
    FireTimer {
        timer_id: u64,
    },
    Shutdown,
}

enum NativeEvent {
    Call {
        action: String,
        payload: String,
    },
    HttpFinished {
        request_id: String,
        response: Result<SourceHttpResponse, String>,
    },
    TimerFired {
        timer_id: u64,
    },
    JsExited,
}

#[derive(Debug, Deserialize)]
struct NativeTimer {
    id: u64,
    delay: u64,
}

impl PlaybackRuntime {
    pub async fn ensure_ready(&self, config: MusicSourceRuntimeConfig) -> Result<(), String> {
        let activation = self.source_activation(config.id)?;
        let _activation = activation.lock().await;
        let should_wait = {
            let state = self.lock()?;
            match state.active.get(&config.id) {
                Some(active)
                    if active.config.updated_at == config.updated_at && active.handle.is_some() =>
                {
                    match &active.phase {
                        RuntimePhase::Ready => return Ok(()),
                        RuntimePhase::Failed(message) => {
                            return Err(format!(
                                "音乐源「{}」初始化失败：{message}",
                                active.config.name
                            ));
                        }
                        RuntimePhase::Loading => true,
                    }
                }
                _ => false,
            }
        };
        if should_wait {
            let result = self.wait_until_ready(config.id, config.updated_at).await;
            if result.is_err() {
                self.destroy_source(config.id);
            }
            return result;
        }

        self.destroy_source(config.id);
        let runtime_id = {
            let mut state = self.lock()?;
            state.runtime_sequence = state.runtime_sequence.wrapping_add(1);
            state.runtime_sequence
        };
        let handle = start_quickjs_source(&config, runtime_id, Arc::downgrade(&self.state))?;
        {
            let mut state = self.lock()?;
            state.active.insert(
                config.id,
                ActiveRuntime {
                    runtime_id,
                    config: config.clone(),
                    phase: RuntimePhase::Loading,
                    sources: BTreeMap::new(),
                    handle: Some(handle.clone()),
                },
            );
        }
        if let Err(error) = handle.start() {
            self.destroy_source(config.id);
            return Err(format!("无法启动音乐源运行时：{error}"));
        }
        let result = self.wait_until_ready(config.id, config.updated_at).await;
        if result.is_err() {
            self.destroy_source(config.id);
        }
        result
    }

    pub async fn supported_qualities(
        &self,
        source: crate::MusicSourceAdapter::models::SourceId,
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
        source: crate::MusicSourceAdapter::models::SourceId,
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
        source: crate::MusicSourceAdapter::models::SourceId,
        source_id: i64,
        updated_at: i64,
        music_info: JsonValue,
        quality: &str,
    ) -> Result<String, String> {
        let (handle, request_id, receiver) = {
            let mut state = self.lock()?;
            let active = state
                .active
                .get(&source_id)
                .filter(|active| active.config.updated_at == updated_at)
                .ok_or_else(|| "音乐源运行时已被切换".to_owned())?;
            if !matches!(active.phase, RuntimePhase::Ready) {
                return Err("音乐源尚未初始化完成".to_owned());
            }
            let handle = active
                .handle
                .clone()
                .ok_or_else(|| "音乐源运行线程不可用".to_owned())?;
            let runtime_id = active.runtime_id;
            state.request_sequence = state.request_sequence.wrapping_add(1);
            let request_id = format!("{:x}-{}", timestamp_millis(), state.request_sequence);
            let (sender, receiver) = oneshot::channel();
            state.pending.insert(
                request_id.clone(),
                PendingRequest {
                    source_id,
                    updated_at,
                    runtime_id,
                    sender,
                },
            );
            (handle, request_id, receiver)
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
        if let Err(error) = handle.dispatch(payload) {
            return Err(format!("无法向音乐源发送请求：{error}"));
        }
        let response = match tokio::time::timeout(RESPONSE_TIMEOUT, receiver).await {
            Ok(Ok(response)) => response,
            Ok(Err(_)) => return Err("音乐源运行线程已停止响应".to_owned()),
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

    pub(in crate::playback) fn close_media_stream(&self, token: Option<&str>) {
        self.media.close_stream(token);
    }

    pub(in crate::playback) fn media_stream(
        &self,
        token: &str,
    ) -> Option<Arc<super::super::stream::MediaStream>> {
        self.media.stream(token)
    }

    pub fn start_resolution_session(
        &self,
        receiver: MusicResolutionReceiver,
        cancel: oneshot::Sender<()>,
        request_id: Option<u64>,
    ) -> Result<String, String> {
        let mut state = self
            .resolution
            .lock()
            .map_err(|_| "播放解析会话状态已损坏".to_owned())?;
        if let Some(id) = request_id {
            if id <= state.latest_request || id > 9_007_199_254_740_991 {
                return Err("播放请求已失效".to_owned());
            }
            state.latest_request = id;
        }
        if let Some((_, previous)) = state.current.take() {
            let _ = previous.cancel.send(());
        }
        state.sequence = state.sequence.wrapping_add(1);
        let session_id = format!("resolution-{:x}-{}", timestamp_millis(), state.sequence);
        state.current = Some((
            session_id.clone(),
            ResolutionSession {
                request_id,
                receiver,
                cancel,
            },
        ));
        Ok(session_id)
    }

    // The WebView can switch tracks before the first candidate and its session ID arrive.
    pub fn cancel_request(&self, request_id: u64) -> Result<(), String> {
        if !(1..=9_007_199_254_740_991).contains(&request_id) {
            return Err("播放请求编号无效".to_owned());
        }
        let mut state = self
            .resolution
            .lock()
            .map_err(|_| "播放解析会话状态已损坏".to_owned())?;
        state.latest_request = state.latest_request.max(request_id);
        if state
            .current
            .as_ref()
            .is_some_and(|(_, session)| session.request_id == Some(request_id))
            && let Some((_, session)) = state.current.take()
        {
            let _ = session.cancel.send(());
        }
        Ok(())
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
                    RuntimePhase::Loading => {}
                }
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("音乐源初始化超时，请检查脚本内容".to_owned());
            }
            tokio::time::sleep(READY_POLL_INTERVAL).await;
        }
    }

    fn destroy_source(&self, source_id: i64) {
        if let Ok(mut state) = self.state.lock() {
            state
                .pending
                .retain(|_, pending| pending.source_id != source_id);
            state.active.remove(&source_id);
        }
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

fn start_quickjs_source(
    config: &MusicSourceRuntimeConfig,
    runtime_id: u64,
    state: Weak<Mutex<RuntimeState>>,
) -> Result<QuickJsHandle, String> {
    let (event_sender, event_receiver) = mpsc::channel(NATIVE_EVENT_QUEUE_CAPACITY);
    let (command_sender, command_receiver) = mpsc::unbounded_channel();
    let worker_config = config.clone();
    let worker_events = event_sender.clone();
    std::thread::Builder::new()
        .name(format!("strmusic-source-{}", config.id))
        .spawn(move || run_quickjs_worker(worker_config, worker_events, command_receiver))
        .map_err(|error| format!("无法创建音乐源运行线程：{error}"))?;

    let supervisor_commands = command_sender.clone();
    spawn(run_source_supervisor(
        config.id,
        config.updated_at,
        runtime_id,
        event_sender,
        event_receiver,
        supervisor_commands,
        state,
    ));
    Ok(QuickJsHandle {
        commands: command_sender,
    })
}

struct WorkerExitGuard {
    sender: mpsc::Sender<NativeEvent>,
}

impl Drop for WorkerExitGuard {
    fn drop(&mut self) {
        let _ = self.sender.blocking_send(NativeEvent::JsExited);
    }
}

fn run_quickjs_worker(
    config: MusicSourceRuntimeConfig,
    events: mpsc::Sender<NativeEvent>,
    mut commands: mpsc::UnboundedReceiver<JsCommand>,
) {
    let _exit = WorkerExitGuard {
        sender: events.clone(),
    };
    match commands.blocking_recv() {
        Some(JsCommand::Start) => {}
        Some(JsCommand::Shutdown) | None => return,
        Some(_) => {
            report_worker_failure(&events, "音乐源运行命令顺序无效");
            return;
        }
    }
    if let Err(error) = run_quickjs_session(&config, &events, &mut commands) {
        report_worker_failure(&events, &error);
    }
}

fn run_quickjs_session(
    config: &MusicSourceRuntimeConfig,
    events: &mpsc::Sender<NativeEvent>,
    commands: &mut mpsc::UnboundedReceiver<JsCommand>,
) -> Result<(), String> {
    let runtime = Runtime::new().map_err(|error| format!("无法创建 QuickJS 运行时：{error}"))?;
    runtime.set_memory_limit(QUICKJS_MEMORY_LIMIT);
    runtime.set_max_stack_size(QUICKJS_STACK_LIMIT);
    let started_at = Instant::now();
    let deadline_ms = Arc::new(AtomicU64::new(0));
    let interrupt_deadline = deadline_ms.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let deadline = interrupt_deadline.load(Ordering::Relaxed);
        deadline != 0 && started_at.elapsed().as_millis() as u64 >= deadline
    })));

    let context =
        Context::full(&runtime).map_err(|error| format!("无法创建 QuickJS 上下文：{error}"))?;
    context.with(|ctx| {
        install_runtime_bridge(&ctx, events.clone())
            .map_err(|error| format!("无法初始化音乐源原生桥：{error}"))?;
        let source_info = json!({
            "id": config.id.to_string(),
            "name": config.name,
            "description": config.description,
            "author": config.author,
            "version": config.version,
            "homepage": config.homepage,
        });
        let bootstrap = format!(
            "globalThis.__strmusicSourceInfo = {};\nglobalThis.__strmusicEnv = {};\n",
            serde_json::to_string(&source_info).map_err(|_| "无法序列化音乐源信息".to_owned())?,
            serde_json::to_string(RUNTIME_ENV).map_err(|_| "无法序列化音乐源环境".to_owned())?
        );
        eval_script(
            &ctx,
            bootstrap,
            "strmusic-runtime-bootstrap.js",
            &deadline_ms,
            started_at,
        )?;
        eval_script(
            &ctx,
            include_str!("preload.js").to_owned(),
            "strmusic-runtime-preload.js",
            &deadline_ms,
            started_at,
        )?;
        eval_script(
            &ctx,
            config.script.clone(),
            "strmusic-user-source.js",
            &deadline_ms,
            started_at,
        )?;

        while let Some(command) = commands.blocking_recv() {
            match command {
                JsCommand::Start => {
                    report_worker_failure(events, "音乐源已经启动");
                }
                JsCommand::Dispatch { payload } => {
                    if let Err(error) = dispatch_request(&ctx, &payload, &deadline_ms, started_at) {
                        send_failed_response(events, &payload, &error);
                    }
                }
                JsCommand::HttpResponse {
                    request_id,
                    response,
                } => {
                    if let Err(error) = dispatch_http_response(
                        &ctx,
                        &request_id,
                        response,
                        &deadline_ms,
                        started_at,
                    ) {
                        report_worker_failure(events, &error);
                    }
                }
                JsCommand::FireTimer { timer_id } => {
                    let script = format!("globalThis.__strmusicFireTimer({timer_id});");
                    if let Err(error) = eval_script(
                        &ctx,
                        script,
                        "strmusic-runtime-timer.js",
                        &deadline_ms,
                        started_at,
                    ) {
                        report_worker_failure(events, &error);
                    }
                }
                JsCommand::Shutdown => break,
            }
        }
        Ok(())
    })
}

fn install_runtime_bridge<'js>(
    ctx: &Ctx<'js>,
    events: mpsc::Sender<NativeEvent>,
) -> rquickjs::Result<()> {
    let call_events = events.clone();
    let native_call = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, action: String, payload: String| -> rquickjs::Result<()> {
            if payload.len() > MAX_NATIVE_PAYLOAD_BYTES {
                return Err(Exception::throw_message(&ctx, "音乐源原生调用内容过大"));
            }
            call_events
                .blocking_send(NativeEvent::Call { action, payload })
                .map_err(|_| Exception::throw_message(&ctx, "音乐源原生事件队列已关闭"))?;
            Ok(())
        },
    )?;
    ctx.globals().set("__strmusic_native_call__", native_call)?;

    let native_zlib = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, mode: String, input: String| -> rquickjs::Result<String> {
            transform_zlib(&ctx, &mode, &input)
        },
    )?;
    ctx.globals().set("__strmusic_native_zlib__", native_zlib)?;

    let native_aes = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>,
              mode: String,
              input: String,
              key: String,
              iv: String|
              -> rquickjs::Result<String> { transform_aes(&ctx, &mode, &input, &key, &iv) },
    )?;
    ctx.globals().set("__strmusic_native_aes__", native_aes)?;

    let native_rsa = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, input: String, key: String| -> rquickjs::Result<String> {
            transform_rsa(&ctx, &input, &key)
        },
    )?;
    ctx.globals().set("__strmusic_native_rsa__", native_rsa)?;
    Ok(())
}

fn transform_aes(
    ctx: &Ctx<'_>,
    mode: &str,
    input: &str,
    key: &str,
    iv: &str,
) -> rquickjs::Result<String> {
    transform_aes_native(mode, input, key, iv)
        .map_err(|message| Exception::throw_message(ctx, &message))
}

fn transform_aes_native(mode: &str, input: &str, key: &str, iv: &str) -> Result<String, String> {
    let input = decode_crypto_input("AES 输入", input)?;
    let key = decode_crypto_input("AES 密钥", key)?;
    if key.len() != 16 {
        return Err("AES-128 密钥必须为 16 字节".to_owned());
    }
    let output = match mode {
        "aes-128-cbc" => {
            let iv = decode_crypto_input("AES IV", iv)?;
            let mut padded_iv = [0u8; 16];
            let length = iv.len().min(padded_iv.len());
            padded_iv[..length].copy_from_slice(&iv[..length]);
            CbcEncryptor::<Aes128>::new_from_slices(&key, &padded_iv)
                .map_err(|_| "AES-CBC 参数无效".to_owned())?
                .encrypt_padded_vec_mut::<Pkcs7>(&input)
        }
        "aes-128-ecb" => {
            if !input.len().is_multiple_of(16) {
                return Err("AES-ECB 输入长度必须是 16 字节的整数倍".to_owned());
            }
            let mut output = input.clone();
            let length = EcbEncryptor::<Aes128>::new_from_slice(&key)
                .map_err(|_| "AES-ECB 参数无效".to_owned())?
                .encrypt_padded_mut::<NoPadding>(&mut output, input.len())
                .map_err(|_| "AES-ECB 输入长度无效".to_owned())?
                .len();
            output.truncate(length);
            output
        }
        _ => return Err(format!("不支持的 AES 模式：{mode}")),
    };
    if output.len() > MAX_CRYPTO_INPUT_BYTES {
        return Err("AES 输出过大".to_owned());
    }
    Ok(STANDARD.encode(output))
}

fn transform_rsa(ctx: &Ctx<'_>, input: &str, key: &str) -> rquickjs::Result<String> {
    transform_rsa_native(input, key).map_err(|message| Exception::throw_message(ctx, &message))
}

fn transform_rsa_native(input: &str, key: &str) -> Result<String, String> {
    let input = decode_crypto_input("RSA 输入", input)?;
    let key = STANDARD
        .decode(key.trim())
        .map_err(|_| "RSA 公钥不是有效的 Base64".to_owned())?;
    if key.len() > 16 * 1024 {
        return Err("RSA 公钥过大".to_owned());
    }
    let public_key = RsaPublicKey::from_public_key_der(&key)
        .map_err(|error| format!("无法解析 RSA 公钥：{error}"))?;
    if public_key.size() > 512 {
        return Err("RSA 公钥不能超过 4096 位".to_owned());
    }
    if public_key.e().bits() > 64 {
        return Err("RSA 公钥指数过大".to_owned());
    }
    let modulus_bytes = public_key.size();
    if input.len() > modulus_bytes {
        return Err("RSA 输入长度超过密钥长度".to_owned());
    }
    let message = BigUint::from_bytes_be(&input);
    if message >= *public_key.n() {
        return Err("RSA 输入数值超过模数".to_owned());
    }
    let encrypted = message.modpow(public_key.e(), public_key.n()).to_bytes_be();
    let mut output = vec![0u8; modulus_bytes.saturating_sub(encrypted.len())];
    output.extend_from_slice(&encrypted);
    Ok(STANDARD.encode(output))
}

fn decode_crypto_input(label: &str, input: &str) -> Result<Vec<u8>, String> {
    let bytes = STANDARD
        .decode(input)
        .map_err(|_| format!("{label}不是有效的 Base64"))?;
    if bytes.len() > MAX_CRYPTO_INPUT_BYTES {
        return Err(format!("{label}过大"));
    }
    Ok(bytes)
}

fn transform_zlib(ctx: &Ctx<'_>, mode: &str, input: &str) -> rquickjs::Result<String> {
    let bytes = STANDARD
        .decode(input)
        .map_err(|_| Exception::throw_message(ctx, "无效的 zlib 输入"))?;
    if bytes.len() > MAX_ZLIB_INPUT_BYTES {
        return Err(Exception::throw_message(ctx, "zlib 输入过大"));
    }
    let output = match mode {
        "decompress" => {
            let mut decoder =
                ZlibDecoder::new(bytes.as_slice()).take(MAX_ZLIB_OUTPUT_BYTES as u64 + 1);
            let mut output = Vec::new();
            decoder.read_to_end(&mut output).map_err(|error| {
                Exception::throw_message(ctx, &format!("zlib 解压失败：{error}"))
            })?;
            output
        }
        "compress" => {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&bytes).map_err(|error| {
                Exception::throw_message(ctx, &format!("zlib 压缩失败：{error}"))
            })?;
            encoder.finish().map_err(|error| {
                Exception::throw_message(ctx, &format!("zlib 压缩失败：{error}"))
            })?
        }
        _ => return Err(Exception::throw_message(ctx, "不支持的音乐源 zlib 模式")),
    };
    if output.len() > MAX_ZLIB_OUTPUT_BYTES {
        return Err(Exception::throw_message(ctx, "zlib 输出过大"));
    }
    Ok(STANDARD.encode(output))
}

fn eval_script(
    ctx: &Ctx<'_>,
    script: String,
    filename: &str,
    deadline_ms: &AtomicU64,
    started_at: Instant,
) -> Result<(), String> {
    deadline_ms.store(
        (started_at.elapsed().as_millis() as u64).saturating_add(EVAL_TIMEOUT.as_millis() as u64),
        Ordering::Relaxed,
    );
    let result = (|| {
        let mut options = EvalOptions::default();
        options.global = true;
        options.strict = false;
        options.filename = Some(filename.to_owned());
        let _: Value<'_> = ctx
            .eval_with_options(script, options)
            .catch(ctx)
            .map_err(format_caught_error)?;
        ctx.drain_jobs()
            .map_err(|error| format_job_error(ctx, error))?;
        Ok(())
    })();
    deadline_ms.store(0, Ordering::Relaxed);
    result
}

fn dispatch_request(
    ctx: &Ctx<'_>,
    payload: &JsonValue,
    deadline_ms: &AtomicU64,
    started_at: Instant,
) -> Result<(), String> {
    let payload = serde_json::to_string(payload).map_err(|_| "无法序列化音乐源请求".to_owned())?;
    eval_script(
        ctx,
        format!("globalThis.__strmusicDispatchRequest({payload});"),
        "strmusic-runtime-request.js",
        deadline_ms,
        started_at,
    )
}

fn dispatch_http_response(
    ctx: &Ctx<'_>,
    request_id: &str,
    response: Result<SourceHttpResponse, String>,
    deadline_ms: &AtomicU64,
    started_at: Instant,
) -> Result<(), String> {
    let payload = match response {
        Ok(response) => json!({
            "requestId": request_id,
            "response": response,
        }),
        Err(message) => json!({
            "requestId": request_id,
            "error": sanitize_error(&message),
        }),
    };
    let payload =
        serde_json::to_string(&payload).map_err(|_| "无法序列化音乐源网络响应".to_owned())?;
    eval_script(
        ctx,
        format!("globalThis.__strmusicHandleHttpResponse({payload});"),
        "strmusic-runtime-http.js",
        deadline_ms,
        started_at,
    )
}

fn format_caught_error(error: CaughtError<'_>) -> String {
    match error {
        CaughtError::Exception(exception) => exception
            .message()
            .filter(|message| !message.trim().is_empty())
            .or_else(|| exception.stack())
            .unwrap_or_else(|| "音乐源脚本执行失败".to_owned()),
        CaughtError::Value(value) => format!("音乐源脚本执行失败：{value:?}"),
        CaughtError::Error(error) => error.to_string(),
    }
}

fn format_job_error(ctx: &Ctx<'_>, error: rquickjs::JobError) -> String {
    let Ok(value) = error.into_value(ctx) else {
        return "音乐源异步任务执行失败".to_owned();
    };
    let Some(object) = value.into_object() else {
        return "音乐源异步任务执行失败".to_owned();
    };
    let Some(exception) = Exception::from_object(object) else {
        return "音乐源异步任务执行失败".to_owned();
    };
    exception
        .message()
        .filter(|message| !message.trim().is_empty())
        .or_else(|| exception.stack())
        .unwrap_or_else(|| "音乐源异步任务执行失败".to_owned())
}

fn report_worker_failure(events: &mpsc::Sender<NativeEvent>, message: &str) {
    let payload = serde_json::to_string(&json!({
        "message": sanitize_error(message),
    }))
    .unwrap_or_else(|_| "{\"message\":\"音乐源脚本执行失败\"}".to_owned());
    let _ = events.blocking_send(NativeEvent::Call {
        action: "failed".to_owned(),
        payload,
    });
}

fn send_failed_response(events: &mpsc::Sender<NativeEvent>, request: &JsonValue, message: &str) {
    let Some(request_id) = request.get("requestId").and_then(JsonValue::as_str) else {
        return;
    };
    let payload = serde_json::to_string(&json!({
        "requestId": request_id,
        "status": false,
        "message": sanitize_error(message),
    }))
    .unwrap_or_default();
    let _ = events.blocking_send(NativeEvent::Call {
        action: "response".to_owned(),
        payload,
    });
}

async fn run_source_supervisor(
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
    event_sender: mpsc::Sender<NativeEvent>,
    mut event_receiver: mpsc::Receiver<NativeEvent>,
    commands: mpsc::UnboundedSender<JsCommand>,
    state: Weak<Mutex<RuntimeState>>,
) {
    let mut http_requests = HashMap::<String, JoinHandle<()>>::new();
    let mut timers = HashMap::<u64, JoinHandle<()>>::new();
    while let Some(event) = event_receiver.recv().await {
        match event {
            NativeEvent::Call { action, payload } => match action.as_str() {
                "init" => {
                    let request = serde_json::from_str::<SourceRuntimeInitRequest>(&payload);
                    match request {
                        Ok(request) => {
                            if let Err(error) = apply_initialization(
                                &state, source_id, updated_at, runtime_id, request,
                            ) {
                                report_supervisor_failure(
                                    &state, source_id, updated_at, runtime_id, &error,
                                );
                            }
                        }
                        Err(_) => report_supervisor_failure(
                            &state,
                            source_id,
                            updated_at,
                            runtime_id,
                            "音乐源初始化响应格式无效",
                        ),
                    }
                }
                "failed" => {
                    let message = serde_json::from_str::<SourceRuntimeFailureRequest>(&payload)
                        .ok()
                        .and_then(|request| request.message)
                        .unwrap_or_else(|| "音乐源脚本执行失败".to_owned());
                    apply_failure(&state, source_id, updated_at, runtime_id, &message);
                }
                "response" => {
                    let request =
                        match serde_json::from_str::<SourceRuntimeResponseRequest>(&payload) {
                            Ok(request) => request,
                            Err(_) => {
                                log_source_error(source_id, "音乐源响应格式无效");
                                continue;
                            }
                        };
                    if let Err(error) =
                        apply_response(&state, source_id, updated_at, runtime_id, request)
                    {
                        log_source_error(source_id, &error);
                    }
                }
                "http" => {
                    let request = match serde_json::from_str::<SourceHttpRequest>(&payload) {
                        Ok(request) => request,
                        Err(_) => {
                            log_source_error(source_id, "音乐源网络请求格式无效");
                            continue;
                        }
                    };
                    let request_id = request.request_id.clone();
                    if http_requests.contains_key(&request_id) {
                        let _ = commands.send(JsCommand::HttpResponse {
                            request_id,
                            response: Err("音乐源网络请求编号重复".to_owned()),
                        });
                        continue;
                    }
                    if http_requests.len() >= MAX_CONCURRENT_HTTP_REQUESTS {
                        let _ = commands.send(JsCommand::HttpResponse {
                            request_id,
                            response: Err("音乐源并发网络请求过多".to_owned()),
                        });
                        continue;
                    }
                    let map_request_id = request_id.clone();
                    let result_sender = event_sender.clone();
                    let handle = spawn(async move {
                        let response = network::request(request).await;
                        let _ = result_sender
                            .send(NativeEvent::HttpFinished {
                                request_id,
                                response,
                            })
                            .await;
                    });
                    http_requests.insert(map_request_id, handle);
                }
                "http.cancel" => {
                    if let Some(request_id) = parse_request_id(&payload)
                        && let Some(handle) = http_requests.remove(&request_id)
                    {
                        handle.abort();
                    }
                }
                "timer" => {
                    let timer = match serde_json::from_str::<NativeTimer>(&payload) {
                        Ok(timer) => timer,
                        Err(_) => {
                            log_source_error(source_id, "音乐源定时器参数无效");
                            continue;
                        }
                    };
                    if let Some(previous) = timers.remove(&timer.id) {
                        previous.abort();
                    }
                    let delay = timer.delay.min(MAX_TIMER_DELAY_MS);
                    let result_sender = event_sender.clone();
                    let handle = spawn(async move {
                        tokio::time::sleep(Duration::from_millis(delay)).await;
                        let _ = result_sender
                            .send(NativeEvent::TimerFired { timer_id: timer.id })
                            .await;
                    });
                    timers.insert(timer.id, handle);
                }
                "timer.clear" => {
                    if let Some(timer_id) = parse_timer_id(&payload)
                        && let Some(handle) = timers.remove(&timer_id)
                    {
                        handle.abort();
                    }
                }
                "log" => {
                    log_source_payload(source_id, &payload);
                }
                "updateAlert" => {
                    log_source_payload(source_id, &payload);
                }
                "shutdown" => {
                    break;
                }
                _ => {
                    log_source_error(source_id, "音乐源发出了未知的原生调用");
                }
            },
            NativeEvent::HttpFinished {
                request_id,
                response,
            } => {
                http_requests.remove(&request_id);
                let _ = commands.send(JsCommand::HttpResponse {
                    request_id,
                    response,
                });
            }
            NativeEvent::TimerFired { timer_id } => {
                timers.remove(&timer_id);
                let _ = commands.send(JsCommand::FireTimer { timer_id });
            }
            NativeEvent::JsExited => break,
        }
    }

    for (_, handle) in http_requests {
        handle.abort();
    }
    for (_, handle) in timers {
        handle.abort();
    }
    mark_runtime_exited(&state, source_id, updated_at, runtime_id);
}

fn parse_request_id(payload: &str) -> Option<String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct CancelRequest {
        request_id: String,
    }
    serde_json::from_str::<CancelRequest>(payload)
        .ok()
        .map(|request| request.request_id)
        .filter(|request_id| !request_id.is_empty() && request_id.len() <= 80)
}

fn parse_timer_id(payload: &str) -> Option<u64> {
    #[derive(Deserialize)]
    struct ClearTimer {
        id: u64,
    }
    serde_json::from_str::<ClearTimer>(payload)
        .ok()
        .map(|timer| timer.id)
}

fn apply_initialization(
    state: &Weak<Mutex<RuntimeState>>,
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
    request: SourceRuntimeInitRequest,
) -> Result<(), String> {
    let Some(state) = state.upgrade() else {
        return Ok(());
    };
    let mut state = state
        .lock()
        .map_err(|_| "音乐源运行时状态已损坏".to_owned())?;
    let Some(active) = state
        .active
        .get_mut(&source_id)
        .filter(|active| active.config.updated_at == updated_at && active.runtime_id == runtime_id)
    else {
        return Ok(());
    };
    if !request.status {
        active.phase = RuntimePhase::Failed(sanitize_error(
            request.message.as_deref().unwrap_or("脚本未返回初始化结果"),
        ));
        return Ok(());
    }
    let supported = normalize_sources(request.sources.unwrap_or_default());
    if supported.is_empty() {
        active.phase = RuntimePhase::Failed("脚本没有声明可用的音乐平台".to_owned());
        return Ok(());
    }
    active.sources = supported.clone();
    active.phase = RuntimePhase::Ready;
    state
        .capabilities
        .insert((source_id, updated_at), supported);
    Ok(())
}

fn apply_failure(
    state: &Weak<Mutex<RuntimeState>>,
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
    message: &str,
) {
    let Some(state) = state.upgrade() else {
        return;
    };
    let Ok(mut state) = state.lock() else {
        return;
    };
    let Some(active) = state
        .active
        .get_mut(&source_id)
        .filter(|active| active.config.updated_at == updated_at && active.runtime_id == runtime_id)
    else {
        return;
    };
    if !matches!(active.phase, RuntimePhase::Ready) {
        active.phase = RuntimePhase::Failed(sanitize_error(message));
    }
}

fn apply_response(
    state: &Weak<Mutex<RuntimeState>>,
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
    request: SourceRuntimeResponseRequest,
) -> Result<(), String> {
    if request.request_id.len() > 80 {
        return Err("音乐源响应编号无效".to_owned());
    }
    let Some(state) = state.upgrade() else {
        return Ok(());
    };
    let mut state = state
        .lock()
        .map_err(|_| "音乐源运行时状态已损坏".to_owned())?;
    let pending = state
        .pending
        .get(&request.request_id)
        .ok_or_else(|| "音乐源响应已过期".to_owned())?;
    if pending.source_id != source_id
        || pending.updated_at != updated_at
        || pending.runtime_id != runtime_id
    {
        return Err("音乐源响应与请求来源不匹配".to_owned());
    }
    let pending = state
        .pending
        .remove(&request.request_id)
        .ok_or_else(|| "音乐源响应已过期".to_owned())?;
    let _ = pending.sender.send(PendingResponse {
        status: request.status,
        url: request.url,
        message: request.message,
    });
    Ok(())
}

fn mark_runtime_exited(
    state: &Weak<Mutex<RuntimeState>>,
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
) {
    let Some(state) = state.upgrade() else {
        return;
    };
    let Ok(mut state) = state.lock() else {
        return;
    };
    let Some(active) = state
        .active
        .get_mut(&source_id)
        .filter(|active| active.config.updated_at == updated_at && active.runtime_id == runtime_id)
    else {
        return;
    };
    if !matches!(active.phase, RuntimePhase::Failed(_)) {
        active.phase = RuntimePhase::Failed("音乐源运行线程已停止".to_owned());
    }
    active.handle = None;
}

fn report_supervisor_failure(
    state: &Weak<Mutex<RuntimeState>>,
    source_id: i64,
    updated_at: i64,
    runtime_id: u64,
    message: &str,
) {
    apply_failure(state, source_id, updated_at, runtime_id, message);
    log_source_error(source_id, message);
}

fn log_source_payload(source_id: i64, payload: &str) {
    #[derive(Deserialize)]
    struct LogPayload {
        #[serde(default)]
        level: String,
        #[serde(default)]
        message: String,
    }
    let Ok(log) = serde_json::from_str::<LogPayload>(payload) else {
        return;
    };
    let message = sanitize_error(&log.message);
    if matches!(log.level.as_str(), "warn" | "error") {
        log_source_error(source_id, &message);
    } else {
        #[cfg(debug_assertions)]
        eprintln!("[music-source:{source_id}] {message}");
    }
}

fn log_source_error(source_id: i64, message: &str) {
    eprintln!("[music-source:{source_id}] {}", sanitize_error(message));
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

fn validate_resolution_session_id(session_id: &str) -> Result<(), String> {
    if session_id.is_empty()
        || session_id.len() > MAX_RESOLUTION_SESSION_ID_CHARS
        || !session_id.starts_with("resolution-")
    {
        return Err("播放解析会话编号无效".to_owned());
    }
    Ok(())
}

fn timestamp_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MusicSourceAdapter::models::SourceId;
    use std::time::Instant;

    fn source_config(script: &str) -> MusicSourceRuntimeConfig {
        MusicSourceRuntimeConfig {
            id: 7,
            name: "test-source".to_owned(),
            description: String::new(),
            author: String::new(),
            version: "1.0.0".to_owned(),
            homepage: String::new(),
            updated_at: 100,
            script: script.to_owned(),
        }
    }

    fn active_runtime() -> ActiveRuntime {
        ActiveRuntime {
            runtime_id: 1,
            config: source_config(""),
            phase: RuntimePhase::Ready,
            sources: BTreeMap::new(),
            handle: None,
        }
    }

    fn start_test_worker(
        script: &str,
    ) -> (
        mpsc::UnboundedSender<JsCommand>,
        mpsc::Receiver<NativeEvent>,
        std::thread::JoinHandle<()>,
    ) {
        let (event_sender, event_receiver) = mpsc::channel(NATIVE_EVENT_QUEUE_CAPACITY);
        let (command_sender, command_receiver) = mpsc::unbounded_channel();
        let config = source_config(script);
        let handle =
            std::thread::spawn(move || run_quickjs_worker(config, event_sender, command_receiver));
        command_sender
            .send(JsCommand::Start)
            .expect("start quickjs worker");
        (command_sender, event_receiver, handle)
    }

    fn next_native_call(
        receiver: &mut mpsc::Receiver<NativeEvent>,
        expected_action: &str,
    ) -> String {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match receiver.try_recv() {
                Ok(NativeEvent::Call { action, payload }) if action == expected_action => {
                    return payload;
                }
                Ok(_) => {}
                Err(mpsc::error::TryRecvError::Empty) => {
                    assert!(Instant::now() < deadline, "等待 QuickJS 事件超时");
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    panic!("QuickJS 事件通道提前关闭");
                }
            }
        }
    }

    #[test]
    fn quickjs_initializes_and_resolves_a_music_url() {
        let script = r#"
          lx.on(lx.EVENT_NAMES.request, ({ source, action, info }) => {
            console.group('musicUrl');
            if (source !== 'kw' || action !== 'musicUrl' || info.type !== '320k') {
              throw new Error('unexpected request');
            }
            console.groupEnd();
            return 'https://example.com/audio.mp3';
          });
          lx.send(lx.EVENT_NAMES.inited, {
            status: true,
            sources: {
              kw: {
                type: 'music',
                actions: ['musicUrl'],
                qualitys: ['128k', '320k'],
              },
            },
          });
        "#;
        let (commands, mut events, thread) = start_test_worker(script);
        let init = next_native_call(&mut events, "init");
        let init: SourceRuntimeInitRequest =
            serde_json::from_str(&init).expect("valid init payload");
        assert!(init.status);
        assert_eq!(
            init.sources.as_ref().expect("sources")["kw"].qualitys,
            vec!["128k".to_owned(), "320k".to_owned()]
        );

        commands
            .send(JsCommand::Dispatch {
                payload: json!({
                    "requestId": "request-1",
                    "source": "kw",
                    "action": "musicUrl",
                    "info": {
                        "type": "320k",
                        "musicInfo": { "id": "123" },
                    },
                }),
            })
            .expect("dispatch request");
        let response = next_native_call(&mut events, "response");
        let response: SourceRuntimeResponseRequest =
            serde_json::from_str(&response).expect("valid response payload");
        assert_eq!(response.request_id, "request-1");
        assert!(response.status);
        assert_eq!(
            response.url.as_deref(),
            Some("https://example.com/audio.mp3")
        );
        drop(commands);
        thread.join().expect("quickjs worker exits");
    }

    #[test]
    fn quickjs_supports_promises_and_native_zlib() {
        let script = r#"
          const buffer = lx.utils.buffer.from('StrMusic');
          lx.utils.zlib.deflate(buffer)
            .then((deflated) => lx.utils.zlib.inflate(deflated))
            .then((inflated) => {
              if (inflated.toString('utf8') !== 'StrMusic') {
                throw new Error('zlib roundtrip failed');
              }
              lx.send(lx.EVENT_NAMES.inited, {
                status: true,
                sources: {
                  kw: {
                    type: 'music',
                    actions: ['musicUrl'],
                    qualitys: ['128k'],
                  },
                },
              });
            })
            .catch((error) => {
              lx.send(lx.EVENT_NAMES.inited, {
                status: false,
                message: error.message,
              });
            });
        "#;
        let (commands, mut events, thread) = start_test_worker(script);
        let init = next_native_call(&mut events, "init");
        let init: SourceRuntimeInitRequest =
            serde_json::from_str(&init).expect("valid init payload");
        assert!(init.status, "{:?}", init.message);
        drop(commands);
        thread.join().expect("quickjs worker exits");
    }

    #[test]
    fn quickjs_supports_native_aes_and_rsa() {
        let script = r#"
          const aes = lx.utils.crypto.aesEncrypt(
            'StrMusic',
            'aes-128-cbc',
            '0123456789abcdef',
            '0123456789abcdef',
          );
          if (aes.toString('base64') !== 'cjdyzfH53cLEhGK5tubhwA==') {
            throw new Error(`unexpected AES result: ${aes.toString('base64')}`);
          }
          const rsa = lx.utils.crypto.rsaEncrypt(
            'StrMusic',
            '-----BEGIN PUBLIC KEY-----\nMIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDC54sCMGlaDdRP//SAhBlTiIRRIygqFJ8Zr3MYaLh9sJSFh8zAp5qzWDEEro44q75Iv5lfuomiGnoq3/fK82IXqUtc9I438BmIcZP7ib47NnNkyp0t2UIFfFlcHrdA4w4bVmYjyXcePNw/gKIfF3EI3tC0odbpiWbiczlfLiFOUwIDAQAB\n-----END PUBLIC KEY-----',
          );
          if (rsa.toString('base64') !== 'e/cG0WT7uOBvSVfa4MRVlgPPb98+5705ADU3wbDN6LoDzns19z9a5C53SFSNI4hGrAvHk5AAhTaikxZM16zxgTSKwf8IkhAS65UIugfOUDe+INUZwJjqX0Fw3AqzDAE7whytq1Hiu3Ou44QEXvFwYE1thXKVZdJoPMjXlCFacak=') {
            throw new Error(`unexpected RSA result: ${rsa.toString('base64')}`);
          }
          lx.send(lx.EVENT_NAMES.inited, {
            status: true,
            sources: {
              kw: {
                type: 'music',
                actions: ['musicUrl'],
                qualitys: ['128k'],
              },
            },
          });
        "#;
        let (commands, mut events, thread) = start_test_worker(script);
        let init = next_native_call(&mut events, "init");
        let init: SourceRuntimeInitRequest =
            serde_json::from_str(&init).expect("valid init payload");
        assert!(init.status, "{:?}", init.message);
        drop(commands);
        thread.join().expect("quickjs worker exits");
    }

    #[test]
    fn quickjs_rejects_invalid_response_urls() {
        let script = r#"
          lx.on(lx.EVENT_NAMES.request, () => 'file:///tmp/audio.mp3');
          lx.send(lx.EVENT_NAMES.inited, {
            status: true,
            sources: {
              kw: {
                type: 'music',
                actions: ['musicUrl'],
                qualitys: ['128k'],
              },
            },
          });
        "#;
        let (commands, mut events, thread) = start_test_worker(script);
        next_native_call(&mut events, "init");
        commands
            .send(JsCommand::Dispatch {
                payload: json!({
                    "requestId": "request-2",
                    "source": "kw",
                    "action": "musicUrl",
                    "info": {
                        "type": "128k",
                        "musicInfo": { "id": "123" },
                    },
                }),
            })
            .expect("dispatch request");
        let response = next_native_call(&mut events, "response");
        let response: SourceRuntimeResponseRequest =
            serde_json::from_str(&response).expect("valid response payload");
        assert!(!response.status);
        assert!(
            response
                .message
                .as_deref()
                .is_some_and(|message| message.contains("HTTP(S)"))
        );
        drop(commands);
        thread.join().expect("quickjs worker exits");
    }

    #[test]
    fn quickjs_http_bridge_resumes_the_request_promise() {
        let script = r#"
          lx.on(lx.EVENT_NAMES.request, ({ info }) => {
            return new Promise((resolve, reject) => {
              lx.request(
                'https://example.com/api',
                {
                  method: 'POST',
                  headers: { 'content-type': 'application/json' },
                  body: { id: info.musicInfo.id },
                },
                (error, response, body) => {
                  if (error) {
                    reject(error);
                    return;
                  }
                  resolve(body.playUrl);
                },
              );
            });
          });
          lx.send(lx.EVENT_NAMES.inited, {
            status: true,
            sources: {
              kw: {
                type: 'music',
                actions: ['musicUrl'],
                qualitys: ['128k'],
              },
            },
          });
        "#;
        let (commands, mut events, thread) = start_test_worker(script);
        next_native_call(&mut events, "init");
        commands
            .send(JsCommand::Dispatch {
                payload: json!({
                    "requestId": "request-http",
                    "source": "kw",
                    "action": "musicUrl",
                    "info": {
                        "type": "128k",
                        "musicInfo": { "id": "456" },
                    },
                }),
            })
            .expect("dispatch request");
        let http = next_native_call(&mut events, "http");
        let http: SourceHttpRequest =
            serde_json::from_str(&http).expect("valid HTTP request payload");
        assert_eq!(http.url, "https://example.com/api");
        assert_eq!(http.options.method.as_deref(), Some("POST"));
        commands
            .send(JsCommand::HttpResponse {
                request_id: http.request_id,
                response: Ok(SourceHttpResponse {
                    status_code: 200,
                    status_message: "OK".to_owned(),
                    headers: HashMap::new(),
                    bytes: 48,
                    url: "https://example.com/api".to_owned(),
                    raw: r#"{"playUrl":"https://example.com/audio.mp3"}"#.to_owned(),
                    body: String::new(),
                    data_base64: None,
                }),
            })
            .expect("return HTTP response");
        let response = next_native_call(&mut events, "response");
        let response: SourceRuntimeResponseRequest =
            serde_json::from_str(&response).expect("valid response payload");
        assert!(response.status);
        assert_eq!(
            response.url.as_deref(),
            Some("https://example.com/audio.mp3")
        );
        drop(commands);
        thread.join().expect("quickjs worker exits");
    }

    #[test]
    fn quickjs_http_bridge_supports_form_data_and_binary_responses() {
        let script = r#"
          lx.on(lx.EVENT_NAMES.request, () => {
            return new Promise((resolve, reject) => {
              lx.request(
                'https://example.com/upload',
                {
                  method: 'POST',
                  formData: { name: 'value' },
                  binary: true,
                },
                (error, response, body) => {
                  if (error) {
                    reject(error);
                    return;
                  }
                  if (
                    !(body instanceof Uint8Array) ||
                    new TextDecoder().decode(body) !== 'StrMusic'
                  ) {
                    reject(new Error('unexpected binary body'));
                    return;
                  }
                  resolve('https://example.com/audio.mp3');
                },
              );
            });
          });
          lx.send(lx.EVENT_NAMES.inited, {
            status: true,
            sources: {
              kw: {
                type: 'music',
                actions: ['musicUrl'],
                qualitys: ['128k'],
              },
            },
          });
        "#;
        let (commands, mut events, thread) = start_test_worker(script);
        next_native_call(&mut events, "init");
        commands
            .send(JsCommand::Dispatch {
                payload: json!({
                    "requestId": "request-binary",
                    "source": "kw",
                    "action": "musicUrl",
                    "info": {
                        "type": "128k",
                        "musicInfo": { "id": "binary" },
                    },
                }),
            })
            .expect("dispatch request");
        let http = next_native_call(&mut events, "http");
        let http: SourceHttpRequest =
            serde_json::from_str(&http).expect("valid HTTP request payload");
        assert_eq!(http.url, "https://example.com/upload");
        assert_eq!(
            http.options
                .form_data
                .as_ref()
                .and_then(|form| form.get("name")),
            Some(&json!("value"))
        );
        assert!(http.options.binary);
        commands
            .send(JsCommand::HttpResponse {
                request_id: http.request_id,
                response: Ok(SourceHttpResponse {
                    status_code: 200,
                    status_message: "OK".to_owned(),
                    headers: HashMap::new(),
                    bytes: 8,
                    url: "https://example.com/upload".to_owned(),
                    raw: String::new(),
                    body: String::new(),
                    data_base64: Some("U3RyTXVzaWM=".to_owned()),
                }),
            })
            .expect("return binary HTTP response");
        let response = next_native_call(&mut events, "response");
        let response: SourceRuntimeResponseRequest =
            serde_json::from_str(&response).expect("valid response payload");
        assert!(response.status);
        assert_eq!(
            response.url.as_deref(),
            Some("https://example.com/audio.mp3")
        );
        drop(commands);
        thread.join().expect("quickjs worker exits");
    }

    #[test]
    fn playback_runtime_uses_quickjs_and_timer_bridge() {
        let runtime = PlaybackRuntime::default();
        let config = source_config(
            r#"
              lx.on(lx.EVENT_NAMES.request, () => 'https://example.com/audio.mp3');
              setTimeout(() => {
                lx.send(lx.EVENT_NAMES.inited, {
                  status: true,
                  sources: {
                    kw: {
                      type: 'music',
                      actions: ['musicUrl'],
                      qualitys: ['128k'],
                    },
                  },
                });
              }, 0);
            "#,
        );
        let result = tauri::async_runtime::block_on(async {
            runtime.ensure_ready(config).await?;
            runtime
                .resolve(SourceId::Kuwo, 7, 100, json!({ "id": "789" }), "128k")
                .await
        });
        assert_eq!(
            result.expect("quickjs runtime resolves"),
            "https://example.com/audio.mp3"
        );
    }

    #[test]
    fn playback_runtime_reports_quickjs_initialization_failures() {
        let runtime = PlaybackRuntime::default();
        let config = source_config("throw new Error('broken source')");
        let result = tauri::async_runtime::block_on(runtime.ensure_ready(config));
        let error = result.expect_err("broken scripts must not become ready");
        assert!(error.contains("broken source"), "{error}");
        assert!(
            runtime
                .state
                .lock()
                .expect("runtime state")
                .active
                .is_empty()
        );
    }

    #[test]
    #[ignore = "requires STRMUSIC_LX_SCRIPT to point to an external LX Music source"]
    fn initializes_an_external_lx_music_source() {
        let path = std::env::var("STRMUSIC_LX_SCRIPT").expect("STRMUSIC_LX_SCRIPT");
        let script = std::fs::read_to_string(path).expect("read LX Music source script");
        let runtime = PlaybackRuntime::default();
        let result = tauri::async_runtime::block_on(runtime.ensure_ready(source_config(&script)));
        assert!(
            result.is_ok(),
            "{}",
            result.expect_err("source initialization")
        );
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
    fn only_one_resolution_session_is_retained() {
        let runtime = PlaybackRuntime::default();
        let (_first_sender, first_receiver) = mpsc::channel(1);
        let first_receiver = Arc::new(AsyncMutex::new(first_receiver));
        let (first_cancel, mut first_cancelled) = oneshot::channel();
        let first_id = runtime
            .start_resolution_session(first_receiver, first_cancel, Some(1))
            .expect("start first session");

        let (_second_sender, second_receiver) = mpsc::channel(1);
        let second_receiver = Arc::new(AsyncMutex::new(second_receiver));
        let (second_cancel, _second_cancelled) = oneshot::channel();
        let second_id = runtime
            .start_resolution_session(second_receiver, second_cancel, Some(2))
            .expect("start second session");

        assert_ne!(first_id, second_id);
        assert_eq!(first_cancelled.try_recv(), Ok(()));
        assert!(runtime.resolution_receiver(&first_id).is_err());
        runtime.cancel_request(1).expect("late cancel");
        let (_, late_receiver) = mpsc::channel(1);
        assert!(
            runtime
                .start_resolution_session(
                    Arc::new(AsyncMutex::new(late_receiver)),
                    oneshot::channel().0,
                    Some(1)
                )
                .is_err()
        );
        assert!(runtime.resolution_receiver(&second_id).is_ok());
        runtime.cancel_request(2).expect("cancel in flight");
        assert!(runtime.resolution_receiver(&second_id).is_err());
    }

    #[test]
    fn cancelling_a_resolution_session_releases_it() {
        let runtime = PlaybackRuntime::default();
        let (_sender, receiver) = mpsc::channel(1);
        let receiver = Arc::new(AsyncMutex::new(receiver));
        let (cancel, mut cancelled) = oneshot::channel();
        let session_id = runtime
            .start_resolution_session(receiver, cancel, None)
            .expect("start session");

        runtime
            .cancel_resolution_session(&session_id)
            .expect("cancel session");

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
    fn pending_responses_are_bound_to_their_source_version_and_runtime() {
        let runtime = PlaybackRuntime::default();
        let weak_state = Arc::downgrade(&runtime.state);
        let (sender, mut receiver) = oneshot::channel();
        {
            let mut state = runtime.state.lock().expect("runtime state");
            state.active.insert(1, active_runtime());
            state.active.insert(2, active_runtime());
            state.pending.insert(
                "request-1".to_owned(),
                PendingRequest {
                    source_id: 1,
                    updated_at: 100,
                    runtime_id: 1,
                    sender,
                },
            );
        }

        let error = apply_response(
            &weak_state,
            2,
            100,
            1,
            SourceRuntimeResponseRequest {
                request_id: "request-1".to_owned(),
                status: true,
                url: Some("https://example.com/audio.mp3".to_owned()),
                message: None,
            },
        )
        .expect_err("另一个音乐源不能完成请求");
        assert!(error.contains("不匹配"));

        let error = apply_response(
            &weak_state,
            1,
            100,
            2,
            SourceRuntimeResponseRequest {
                request_id: "request-1".to_owned(),
                status: true,
                url: Some("https://example.com/audio.mp3".to_owned()),
                message: None,
            },
        )
        .expect_err("旧运行时不能完成新实例的请求");
        assert!(error.contains("不匹配"));
        assert!(
            runtime
                .state
                .lock()
                .expect("runtime state")
                .pending
                .contains_key("request-1")
        );

        apply_response(
            &weak_state,
            1,
            100,
            1,
            SourceRuntimeResponseRequest {
                request_id: "request-1".to_owned(),
                status: true,
                url: Some("https://example.com/audio.mp3".to_owned()),
                message: None,
            },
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
                updated_at: 100,
                runtime_id: 1,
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
    fn stale_runtime_callbacks_do_not_touch_their_replacement() {
        let runtime = PlaybackRuntime::default();
        let weak_state = Arc::downgrade(&runtime.state);
        {
            let mut state = runtime.state.lock().expect("runtime state");
            let mut replacement = active_runtime();
            replacement.runtime_id = 2;
            state.active.insert(7, replacement);
        }

        apply_initialization(
            &weak_state,
            7,
            100,
            1,
            SourceRuntimeInitRequest {
                status: false,
                message: Some("stale failure".to_owned()),
                sources: None,
            },
        )
        .expect("ignore stale initialization");
        mark_runtime_exited(&weak_state, 7, 100, 1);

        let state = runtime.state.lock().expect("runtime state");
        let active = state.active.get(&7).expect("active runtime");
        assert!(matches!(active.phase, RuntimePhase::Ready));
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
