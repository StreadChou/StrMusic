use super::models::{ValidatedPlaybackRequest, lx_music_info, quality_candidates};
use super::{
    models::{ResolveMusicUrlRequest, ResolvedMusicUrl, validate_request},
    probe::ensure_playable_media_url,
    runtime::{MusicResolutionResult, PlaybackRuntime},
};
use crate::storage::AppStorage;
use crate::storage::MusicSourceRuntimeRef;
use futures_util::{
    future::{Either, select},
    stream::{FuturesUnordered, StreamExt},
};
use std::sync::Arc;
use std::time::Duration;
use tauri::Manager;
use tauri::{AppHandle, State};
use tokio::sync::{mpsc, oneshot};

// The media URL can look valid before the WebView rejects it, so keep fallback candidates
// briefly after the first result; the hard cap also releases sessions abandoned by the UI.
const RESOLUTION_SESSION_TTL: Duration = Duration::from_secs(3 * 60);
const PREFETCH_TIMEOUT: Duration = Duration::from_secs(30);

#[tauri::command]
pub fn close_media_stream(
    runtime: State<'_, PlaybackRuntime>,
    token: String,
) -> Result<(), String> {
    if token.is_empty()
        || token.len() > 80
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        return Err("无效的媒体编号".into());
    }
    runtime.close_media_stream(Some(&token));
    Ok(())
}

#[tauri::command]
pub async fn resolve_music_url(
    app: AppHandle,
    runtime: State<'_, PlaybackRuntime>,
    storage: State<'_, AppStorage>,
    request: ResolveMusicUrlRequest,
    request_id: Option<u64>,
) -> Result<ResolvedMusicUrl, String> {
    let request = validate_request(request)?;
    resolve_validated(&app, runtime.inner(), storage.inner(), request, request_id).await
}

#[tauri::command]
pub async fn prefetch_music_url(
    runtime: State<'_, PlaybackRuntime>,
    storage: State<'_, AppStorage>,
    request: ResolveMusicUrlRequest,
) -> Result<ResolvedMusicUrl, String> {
    let request = validate_request(request)?;
    prefetch_validated(runtime.inner(), storage.inner(), request).await
}

pub(super) async fn prefetch_validated(
    runtime: &PlaybackRuntime,
    storage: &AppStorage,
    request: ValidatedPlaybackRequest,
) -> Result<ResolvedMusicUrl, String> {
    let sources = storage
        .enabled_music_source_refs(request.source.as_id())
        .map_err(|error| error.to_string())?;
    if sources.is_empty() {
        return Err(
            "没有可用的音乐源，请在「系统设置 → 音乐源」启用脚本并允许解析当前平台".to_owned(),
        );
    }
    let prefetch = async {
        let request = &request;
        let mut attempts = FuturesUnordered::new();
        let mut errors = vec![String::new(); sources.len()];
        for (index, source) in sources.into_iter().enumerate() {
            attempts.push(async move {
                let result =
                    resolve_from_source(runtime, storage, &source, request, "", true).await;
                (index, result)
            });
        }
        while let Some((index, result)) = attempts.next().await {
            match result {
                Ok(resolved) => return Ok(resolved),
                Err(error) => errors[index] = error,
            }
        }
        Err(resolution_error(errors))
    };
    tokio::time::timeout(PREFETCH_TIMEOUT, prefetch)
        .await
        .map_err(|_| "预取播放地址超时".to_owned())?
}

pub(super) async fn resolve_validated(
    app: &AppHandle,
    runtime: &PlaybackRuntime,
    storage: &AppStorage,
    request: ValidatedPlaybackRequest,
    request_id: Option<u64>,
) -> Result<ResolvedMusicUrl, String> {
    let sources = storage
        .enabled_music_source_refs(request.source.as_id())
        .map_err(|error| error.to_string())?;
    if sources.is_empty() {
        return Err(
            "没有可用的音乐源，请在「系统设置 → 音乐源」启用脚本并允许解析当前平台".to_owned(),
        );
    }
    let source_count = sources.len();
    let (result_sender, result_receiver) = mpsc::channel(source_count.saturating_add(1));
    let (cancel_sender, cancel_receiver) = oneshot::channel();
    let receiver = Arc::new(tokio::sync::Mutex::new(result_receiver));
    let session_id =
        runtime.start_resolution_session(receiver.clone(), cancel_sender, request_id)?;
    let task_app = app.clone();
    let task_session_id = session_id.clone();
    tauri::async_runtime::spawn(async move {
        run_resolution_attempts(
            task_app,
            sources,
            request,
            task_session_id,
            result_sender,
            cancel_receiver,
        )
        .await;
    });

    let first = {
        let mut receiver = receiver.lock().await;
        receiver.recv().await
    };
    match first {
        Some(Ok(resolved)) => Ok(resolved),
        Some(Err(error)) => {
            runtime.finish_resolution_session(&session_id);
            Err(error)
        }
        None => {
            runtime.finish_resolution_session(&session_id);
            Err("音乐源未能解析当前歌曲的播放地址".to_owned())
        }
    }
}

async fn run_resolution_attempts(
    app: AppHandle,
    sources: Vec<MusicSourceRuntimeRef>,
    request: ValidatedPlaybackRequest,
    session_id: String,
    result_sender: mpsc::Sender<MusicResolutionResult>,
    cancel: oneshot::Receiver<()>,
) {
    let runtime = app.state::<PlaybackRuntime>();
    let storage = app.state::<AppStorage>();
    let runtime = &runtime;
    let storage = &storage;
    let session_id = &session_id;
    let request = &request;
    let mut attempts = FuturesUnordered::new();
    let source_count = sources.len();
    let mut errors = vec![String::new(); source_count];
    for (index, source) in sources.into_iter().enumerate() {
        attempts.push(async move {
            let result =
                resolve_from_source(runtime, storage, &source, request, session_id, false).await;
            (index, result)
        });
    }

    let deadline = tokio::time::Instant::now() + RESOLUTION_SESSION_TTL;
    let mut cancel = std::pin::pin!(cancel);
    let mut expiry = std::pin::pin!(tokio::time::sleep_until(deadline));
    let mut cancelled = false;
    let mut delivered_success = false;
    loop {
        let stop = std::pin::pin!(select(cancel.as_mut(), expiry.as_mut()));
        let next_attempt = std::pin::pin!(attempts.next());
        let next = match select(stop, next_attempt).await {
            Either::Left(_) => {
                cancelled = true;
                break;
            }
            Either::Right((next, _)) => next,
        };
        match next {
            Some((_index, Ok(resolved))) => {
                delivered_success = true;
                if result_sender.send(Ok(resolved)).await.is_err() {
                    cancelled = true;
                    break;
                }
            }
            Some((index, Err(error))) => errors[index] = error,
            None => break,
        }
    }

    if !cancelled {
        let message = if delivered_success {
            "没有更多可用的音乐源候选".to_owned()
        } else {
            resolution_error(errors)
        };
        let _ = result_sender.send(Err(message)).await;
        if delivered_success {
            let _ = tokio::time::timeout_at(deadline, cancel.as_mut()).await;
        }
    }
    runtime.finish_resolution_session(session_id);
}

fn resolution_error(errors: Vec<String>) -> String {
    let detail = errors
        .into_iter()
        .filter(|error| !error.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join("；");
    if detail.is_empty() {
        "音乐源未能解析当前歌曲的播放地址".to_owned()
    } else {
        format!("无法解析播放地址：{detail}")
    }
}

async fn resolve_from_source(
    runtime: &PlaybackRuntime,
    storage: &AppStorage,
    source: &MusicSourceRuntimeRef,
    request: &ValidatedPlaybackRequest,
    session_id: &str,
    verify_playability: bool,
) -> Result<ResolvedMusicUrl, String> {
    match runtime.cached_supports(request.source, source.id, source.updated_at) {
        Ok(Some(false)) => return Err(format!("{}：不支持当前平台", source.name)),
        Ok(_) => {}
        Err(error) => return Err(format!("{}：{error}", source.name)),
    }
    let config = storage
        .music_source_runtime_config(source, request.source.as_id())
        .map_err(|error| format!("{}：{error}", source.name))?;
    runtime
        .ensure_ready(config)
        .await
        .map_err(|error| format!("{}：{error}", source.name))?;
    let supported = runtime
        .supported_qualities(request.source, source.id, source.updated_at)
        .await
        .map_err(|error| format!("{}：{error}", source.name))?;
    let candidates = quality_candidates(&request.qualities, &supported);
    if candidates.is_empty() {
        return Err(format!("{}：没有可用的常见音质", source.name));
    }
    let music_info = lx_music_info(request.source, &request.track);
    let mut errors = Vec::new();
    for quality in candidates {
        match runtime
            .resolve(
                request.source,
                source.id,
                source.updated_at,
                music_info.clone(),
                &quality,
            )
            .await
        {
            Ok(url) => {
                if verify_playability && let Err(error) = ensure_playable_media_url(&url).await {
                    errors.push(format!("{}（{quality}）：{error}", source.name));
                    continue;
                }
                let media_url = runtime
                    .register_media_url(&url)
                    .map_err(|error| format!("{}（{quality}）：{error}", source.name))?;
                return Ok(ResolvedMusicUrl {
                    media_url,
                    source_id: source.id,
                    source_name: source.name.clone(),
                    quality,
                    session_id: session_id.to_owned(),
                });
            }
            Err(error) => errors.push(format!("{}（{quality}）：{error}", source.name)),
        }
    }
    Err(errors.join("；"))
}

#[tauri::command]
pub async fn resolve_next_music_url(
    runtime: State<'_, PlaybackRuntime>,
    session_id: String,
) -> Result<ResolvedMusicUrl, String> {
    next_candidate(runtime.inner(), &session_id).await
}

pub(super) async fn next_candidate(
    runtime: &PlaybackRuntime,
    session_id: &str,
) -> Result<ResolvedMusicUrl, String> {
    let receiver = runtime.resolution_receiver(session_id)?;
    let next = {
        let mut receiver = receiver.lock().await;
        receiver.recv().await
    };
    match next {
        Some(Ok(resolved)) => Ok(resolved),
        Some(Err(error)) => {
            runtime.finish_resolution_session(session_id);
            Err(error)
        }
        None => {
            runtime.finish_resolution_session(session_id);
            Err("没有更多可用的音乐源候选".to_owned())
        }
    }
}

#[tauri::command]
pub fn confirm_music_url_playback(
    runtime: State<'_, PlaybackRuntime>,
    session_id: String,
) -> Result<(), String> {
    runtime.cancel_resolution_session(&session_id)
}

#[tauri::command]
pub fn cancel_music_url_resolution(
    runtime: State<'_, PlaybackRuntime>,
    session_id: String,
    request_id: Option<u64>,
) -> Result<(), String> {
    if let Some(id) = request_id {
        runtime.cancel_request(id)?;
    }
    runtime.cancel_resolution_session(&session_id)
}
