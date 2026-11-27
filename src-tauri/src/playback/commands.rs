#[cfg(desktop)]
use super::models::{ValidatedPlaybackRequest, lx_music_info, quality_candidates};
use super::{
    models::{
        ResolveMusicUrlRequest, ResolvedMusicUrl, SourceRuntimeFailureRequest,
        SourceRuntimeInitRequest, SourceRuntimeResponseRequest, validate_request,
    },
    network::{self, SourceHttpRequest, SourceHttpResponse},
    runtime::PlaybackRuntime,
};
use crate::storage::AppStorage;
#[cfg(desktop)]
use crate::storage::MusicSourceRuntimeRef;
#[cfg(desktop)]
use futures_util::stream::{FuturesUnordered, StreamExt};
#[cfg(desktop)]
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub async fn resolve_music_url(
    app: AppHandle,
    runtime: State<'_, PlaybackRuntime>,
    storage: State<'_, AppStorage>,
    request: ResolveMusicUrlRequest,
) -> Result<ResolvedMusicUrl, String> {
    #[cfg(not(desktop))]
    {
        let _ = (app, runtime, storage, request);
        return Err("自定义音乐源播放目前仅支持桌面端".to_owned());
    }

    #[cfg(desktop)]
    {
        let request = validate_request(request)?;
        resolve_validated(&app, runtime.inner(), storage.inner(), request).await
    }
}

#[cfg(desktop)]
async fn resolve_validated(
    app: &AppHandle,
    runtime: &PlaybackRuntime,
    storage: &AppStorage,
    request: ValidatedPlaybackRequest,
) -> Result<ResolvedMusicUrl, String> {
    let sources = storage
        .enabled_music_source_refs()
        .map_err(|error| error.to_string())?;
    if sources.is_empty() {
        return Err("没有已启用的音乐源，请先在「音乐源」页面启用一个 LX Music 脚本".to_owned());
    }
    let music_info = lx_music_info(request.source, &request.track);
    let request = &request;
    let mut attempts = FuturesUnordered::new();
    let source_count = sources.len();
    let mut errors = vec![String::new(); source_count];
    for (index, source) in sources.into_iter().enumerate() {
        let music_info = music_info.clone();
        attempts.push(async move {
            let result =
                resolve_from_source(app, runtime, storage, &source, request, music_info).await;
            (index, result)
        });
    }
    while let Some((index, result)) = attempts.next().await {
        match result {
            Ok(resolved) => return Ok(resolved),
            Err(error) => errors[index] = error,
        }
    }
    let detail = errors
        .into_iter()
        .filter(|error| !error.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join("；");
    Err(if detail.is_empty() {
        "音乐源未能解析当前歌曲的播放地址".to_owned()
    } else {
        format!("无法解析播放地址：{detail}")
    })
}

#[cfg(desktop)]
async fn resolve_from_source(
    app: &AppHandle,
    runtime: &PlaybackRuntime,
    storage: &AppStorage,
    source: &MusicSourceRuntimeRef,
    request: &ValidatedPlaybackRequest,
    music_info: Value,
) -> Result<ResolvedMusicUrl, String> {
    match runtime.cached_supports(request.source, source.id, source.updated_at) {
        Ok(Some(false)) => return Err(format!("{}：不支持当前平台", source.name)),
        Ok(_) => {}
        Err(error) => return Err(format!("{}：{error}", source.name)),
    }
    let config = storage
        .music_source_runtime_config(source.id)
        .map_err(|error| format!("{}：{error}", source.name))?;
    runtime
        .ensure_ready(app, config)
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
                let media_url = runtime
                    .register_media_url(&url)
                    .map_err(|error| format!("{}（{quality}）：{error}", source.name))?;
                return Ok(ResolvedMusicUrl {
                    media_url,
                    source_id: source.id,
                    source_name: source.name.clone(),
                    quality,
                });
            }
            Err(error) => errors.push(format!("{}（{quality}）：{error}", source.name)),
        }
    }
    Err(errors.join("；"))
}

#[tauri::command]
pub fn source_runtime_bootstrap(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
) -> Result<super::models::SourceRuntimeBootstrap, String> {
    ensure_runtime_window(&webview, runtime.inner())?;
    runtime.bootstrap(webview.label())
}

#[tauri::command]
pub fn source_runtime_start(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
) -> Result<(), String> {
    ensure_runtime_window(&webview, runtime.inner())?;
    runtime.start(webview.label())
}

#[tauri::command]
pub fn source_runtime_inited(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
    request: SourceRuntimeInitRequest,
) -> Result<(), String> {
    ensure_runtime_window(&webview, runtime.inner())?;
    runtime.inited(
        webview.label(),
        request.status,
        request.message,
        request.sources,
    )
}

#[tauri::command]
pub fn source_runtime_failed(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
    request: SourceRuntimeFailureRequest,
) {
    runtime.failed(webview.label(), request.message);
}

#[tauri::command]
pub fn source_runtime_response(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
    request: SourceRuntimeResponseRequest,
) -> Result<(), String> {
    ensure_runtime_window(&webview, runtime.inner())?;
    runtime.complete_response(
        webview.label(),
        request.request_id,
        request.status,
        request.url,
        request.message,
    )
}

#[tauri::command]
pub async fn source_runtime_http(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
    request: SourceHttpRequest,
) -> Result<SourceHttpResponse, String> {
    ensure_runtime_window(&webview, runtime.inner())?;
    network::request(request).await
}

fn ensure_runtime_window(webview: &WebviewWindow, runtime: &PlaybackRuntime) -> Result<(), String> {
    if runtime.is_runtime_window(webview.label()) {
        Ok(())
    } else {
        Err("音乐源运行时调用来源无效".to_owned())
    }
}
