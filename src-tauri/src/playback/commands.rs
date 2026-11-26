use super::{
    models::{
        ResolveMusicUrlRequest, ResolvedMusicUrl, SourceRuntimeFailureRequest,
        SourceRuntimeInitRequest, SourceRuntimeResponseRequest, ValidatedPlaybackRequest,
        lx_music_info, quality_candidates, validate_request,
    },
    network::{self, SourceHttpRequest, SourceHttpResponse},
    runtime::{PlaybackRuntime, SOURCE_RUNTIME_WINDOW},
};
use crate::storage::AppStorage;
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
    let mut errors = Vec::new();
    for source in sources {
        match runtime.cached_supports(request.source, source.id, source.updated_at) {
            Ok(Some(false)) => {
                errors.push(format!("{}：不支持当前平台", source.name));
                continue;
            }
            Ok(_) => {}
            Err(error) => {
                errors.push(format!("{}：{error}", source.name));
                continue;
            }
        }
        let config = match storage.music_source_runtime_config(source.id) {
            Ok(config) => config,
            Err(error) => {
                errors.push(format!("{}：{error}", source.name));
                continue;
            }
        };
        if let Err(error) = runtime.ensure_ready(app, config).await {
            errors.push(format!("{}：{error}", source.name));
            continue;
        }
        let supported = match runtime
            .supported_qualities(request.source, source.id, source.updated_at)
            .await
        {
            Ok(qualities) => qualities,
            Err(error) => {
                errors.push(format!("{}：{error}", source.name));
                continue;
            }
        };
        let candidates = quality_candidates(&request.quality, &supported);
        if candidates.is_empty() {
            errors.push(format!("{}：没有可用的常见音质", source.name));
            continue;
        }
        let music_info = lx_music_info(request.source, &request.track);
        for quality in candidates.into_iter().take(2) {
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
                    let media_url = runtime.register_media_url(&url)?;
                    return Ok(ResolvedMusicUrl {
                        media_url,
                        source_id: source.id,
                        source_name: source.name,
                        quality,
                    });
                }
                Err(error) => errors.push(format!("{}（{quality}）：{error}", source.name)),
            }
        }
    }
    let detail = errors.into_iter().take(6).collect::<Vec<_>>().join("；");
    Err(if detail.is_empty() {
        "音乐源未能解析当前歌曲的播放地址".to_owned()
    } else {
        format!("无法解析播放地址：{detail}")
    })
}

#[tauri::command]
pub fn source_runtime_bootstrap(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
) -> Result<super::models::SourceRuntimeBootstrap, String> {
    ensure_runtime_window(&webview)?;
    runtime.bootstrap(webview.label())
}

#[tauri::command]
pub fn source_runtime_start(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
) -> Result<(), String> {
    ensure_runtime_window(&webview)?;
    runtime.start(webview.label())
}

#[tauri::command]
pub fn source_runtime_inited(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
    request: SourceRuntimeInitRequest,
) -> Result<(), String> {
    ensure_runtime_window(&webview)?;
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
    if webview.label() == SOURCE_RUNTIME_WINDOW {
        runtime.failed(webview.label(), request.message);
    }
}

#[tauri::command]
pub fn source_runtime_response(
    webview: WebviewWindow,
    runtime: State<'_, PlaybackRuntime>,
    request: SourceRuntimeResponseRequest,
) -> Result<(), String> {
    ensure_runtime_window(&webview)?;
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
    request: SourceHttpRequest,
) -> Result<SourceHttpResponse, String> {
    ensure_runtime_window(&webview)?;
    network::request(request).await
}

fn ensure_runtime_window(webview: &WebviewWindow) -> Result<(), String> {
    if webview.label() == SOURCE_RUNTIME_WINDOW {
        Ok(())
    } else {
        Err("音乐源运行时调用来源无效".to_owned())
    }
}
