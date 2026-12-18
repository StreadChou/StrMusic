mod download;
#[cfg(test)]
mod tests;

use futures_util::future::{AbortHandle, Abortable};
use reqwest::{Client, StatusCode, Url, redirect::Policy};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{env::consts, time::Duration};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tokio::sync::Mutex;

const RELEASES: &str = "https://github.com/StreadChou/StrMusic/releases";
const API: &str = "https://api.github.com/repos/StreadChou/StrMusic/releases/latest";
const INVALID: &str = "GitHub 更新信息无效，请查看发布页";
const NETWORK: &str = "无法连接 GitHub，请检查网络后重试";
const BUSY: &str = "正在检查或下载更新，请稍候";
const MAX_METADATA: usize = 512 * 1024;
const MAX_PACKAGE: u64 = 256 * 1024 * 1024;
type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub struct UpdateManager {
    checked: Mutex<Option<UpdateInfo>>,
    cancel: Mutex<Option<AbortHandle>>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    version: String,
    available: bool,
    packages: Vec<Package>,
}

#[derive(Clone, Serialize)]
struct Package {
    name: String,
    label: &'static str,
    size: u64,
    #[serde(skip)]
    sha256: String,
}

fn candidates(os: &str, arch: &str, version: &str) -> Vec<(String, &'static str)> {
    match (os, arch) {
        ("macos", "aarch64" | "x86_64") => {
            let (cpu, label) = if arch == "aarch64" {
                ("aarch64", "Apple Silicon · DMG")
            } else {
                ("x64", "Intel · DMG")
            };
            vec![(format!("StrMusic_{version}_{cpu}.dmg"), label)]
        }
        ("windows", "aarch64" | "x86_64") => {
            let cpu = if arch == "aarch64" { "arm64" } else { "x64" };
            vec![
                (format!("StrMusic_{version}_{cpu}-setup.exe"), "EXE"),
                (format!("StrMusic_{version}_{cpu}_en-US.msi"), "MSI"),
            ]
        }
        ("linux", "x86_64") => vec![
            (format!("StrMusic_{version}_amd64.AppImage"), "AppImage"),
            (format!("StrMusic_{version}_amd64.deb"), "DEB"),
            (format!("StrMusic-{version}-1.x86_64.rpm"), "RPM"),
        ],
        ("android", _) => {
            let mut packages = vec![("StrMusic-universal.apk".into(), "通用版 APK")];
            if arch == "aarch64" {
                packages.insert(0, ("StrMusic-arm64-v8a.apk".into(), "ARM64 APK"));
            }
            packages
        }
        _ => Vec::new(),
    }
}

fn update_info(release: Release, current: &Version, os: &str, arch: &str) -> Result<UpdateInfo> {
    let version = release.tag_name.strip_prefix('v').ok_or(INVALID)?;
    let latest = Version::parse(version).map_err(|_| INVALID)?;
    if release.draft || release.prerelease || !latest.pre.is_empty() || !latest.build.is_empty() {
        return Err(INVALID.into());
    }
    let available = latest.cmp_precedence(current).is_gt();
    let mut packages = Vec::new();
    if available {
        for (name, label) in candidates(os, arch, version) {
            let Some(asset) = release.assets.iter().find(|asset| asset.name == name) else {
                continue;
            };
            let Some(hash) = asset
                .digest
                .as_deref()
                .and_then(|d| d.strip_prefix("sha256:"))
            else {
                continue;
            };
            if asset.state == "uploaded"
                && (1..=MAX_PACKAGE).contains(&asset.size)
                && hash.len() == 64
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                packages.push(Package {
                    name,
                    label,
                    size: asset.size,
                    sha256: hash.to_ascii_lowercase(),
                });
            }
        }
    }
    Ok(UpdateInfo {
        version: version.to_owned(),
        available,
        packages,
    })
}

fn allowed_redirect(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && match url.host_str() {
            Some("github.com") => url
                .path()
                .starts_with("/StreadChou/StrMusic/releases/download/"),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com") => true,
            _ => false,
        }
}

fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("StrMusic/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() <= 4 && allowed_redirect(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| NETWORK.into())
}

async fn latest_release() -> Result<Release> {
    let client = client()?;
    let fetch = |url: &str| client.get(url).timeout(Duration::from_secs(18)).send();
    let manifest = format!("{RELEASES}/latest/download/strmusic-update.json");
    let mut response = fetch(&manifest).await.map_err(|_| NETWORK)?;
    if response.status() == StatusCode::NOT_FOUND {
        // Releases before the update manifest was introduced only expose digests via the API.
        response = fetch(API).await.map_err(|_| NETWORK)?;
    }
    match response.status() {
        StatusCode::OK => {}
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            let latest = fetch(&format!("{RELEASES}/latest"))
                .await
                .map_err(|_| NETWORK)?;
            let tag = latest
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|url| url.strip_prefix(&format!("{RELEASES}/tag/")))
                .ok_or("GitHub 请求过多，请稍后重试或查看发布页")?;
            return Ok(Release {
                tag_name: tag.into(),
                draft: false,
                prerelease: false,
                assets: vec![],
            });
        }
        StatusCode::NOT_FOUND => return Err("GitHub 上还没有正式版本".into()),
        _ => return Err(NETWORK.into()),
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| NETWORK)? {
        if body.len() + chunk.len() > MAX_METADATA {
            return Err(INVALID.into());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| INVALID.into())
}

#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    state: State<'_, UpdateManager>,
) -> Result<UpdateInfo> {
    let mut checked = state.checked.try_lock().map_err(|_| BUSY)?;
    *checked = None;
    let info = update_info(
        latest_release().await?,
        &app.package_info().version,
        consts::OS,
        consts::ARCH,
    )?;
    *checked = Some(info.clone());
    Ok(info)
}

#[tauri::command]
pub async fn download_app_update(
    app: AppHandle,
    state: State<'_, UpdateManager>,
    version: String,
    name: String,
    progress: Channel<u8>,
) -> Result<download::Outcome> {
    let checked = state.checked.try_lock().map_err(|_| BUSY)?;
    let package = checked
        .as_ref()
        .filter(|info| info.version == version)
        .and_then(|info| info.packages.iter().find(|p| p.name == name))
        .ok_or("请重新检查更新后选择安装包")?;
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|_| "无法访问应用缓存目录")?;
    let (handle, registration) = AbortHandle::new_pair();
    *state.cancel.lock().await = Some(handle);
    let result = Abortable::new(
        download::fetch(cache, package, &version, &progress),
        registration,
    )
    .await;
    let cancelled = state.cancel.lock().await.take().is_none();
    let Ok(result) = result else {
        return Ok(download::Outcome::Cancelled);
    };
    if cancelled {
        return Ok(download::Outcome::Cancelled);
    }
    let file = result?;
    let _ = progress.send(100);
    tauri::async_runtime::spawn_blocking(move || download::save(&app, file, &name))
        .await
        .map_err(|_| "保存更新失败")?
}

#[tauri::command]
pub async fn cancel_app_update(state: State<'_, UpdateManager>) -> Result<()> {
    if let Some(handle) = state.cancel.lock().await.take() {
        handle.abort();
    }
    Ok(())
}
