mod engine;
mod merge;
pub(crate) mod model;
mod remote;
#[cfg(test)]
mod tests;
pub(crate) mod transfer;
mod vault;

use crate::storage::{AppStorage, Database};
use engine::{Outcome, Run};
use model::{Backup, Result};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex, time::Duration};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Webdav,
    S3,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceConfig {
    kind: Kind,
    label: String,
    device: String,
    #[serde(default)]
    endpoint: String,
    #[serde(default)]
    account: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    bucket: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    path_style: bool,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Credentials {
    secret: String,
}

impl SourceConfig {
    fn validate(&self, credentials: &Credentials) -> Result<()> {
        let valid = |s: &str, max| {
            !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
        };
        if !valid(&self.device, 160)
            || !valid(&self.label, 160)
            || !valid(&credentials.secret, 16384)
        {
            return Err("请检查同步源名称、设备名称和授权凭据".into());
        }
        if !valid(&self.account, 256) {
            return Err("请检查账号或 Access Key ID".into());
        }
        if self.kind == Kind::Webdav {
            if !self.bucket.is_empty() || !self.region.is_empty() || self.path_style {
                return Err("WebDAV 配置包含无效参数".into());
            }
            remote::directory_url(&self.endpoint, &self.folder)?;
            return Ok(());
        }
        remote::endpoint(&self.endpoint)?;
        if self.folder.len() > 300
            || self.folder.chars().any(char::is_control)
            || self.folder.contains('\\')
            || self.folder.split('/').any(|p| matches!(p, "." | ".."))
        {
            return Err("对象前缀无效".into());
        }
        if !valid(&self.bucket, 63)
            || !valid(&self.region, 64)
            || !self
                .bucket
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        {
            return Err("请检查 S3 存储桶和区域".into());
        }
        Ok(())
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub config: SourceConfig,
    pub automatic: bool,
    pub synced_at: Option<i64>,
    pub connected: bool,
    #[serde(skip)]
    pub sealed: Option<Vec<u8>>,
}

#[derive(Serialize)]
pub struct Status {
    sources: Vec<Source>,
    backups: Vec<Backup>,
    #[serde(rename = "canScanQr")]
    can_scan_qr: bool,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Configure {
    Add {
        #[serde(default, rename = "createFolder")]
        create_folder: bool,
        config: SourceConfig,
        credentials: Credentials,
    },
    Renew {
        id: String,
        credentials: Credentials,
    },
    Automatic {
        id: String,
        enabled: bool,
    },
    Remove {
        id: String,
    },
}

pub struct SyncManager {
    operation: Mutex<()>,
    key_path: PathBuf,
}

impl SyncManager {
    pub fn new(key_path: PathBuf) -> Self {
        Self {
            operation: Mutex::new(()),
            key_path,
        }
    }

    fn credentials(&self, source: &Source) -> Result<Credentials> {
        let data = source.sealed.as_ref().ok_or("请先更新同步源授权")?;
        vault::open(&self.key_path, &source.id, &source.config, data.clone())
    }
}

const BUSY: &str = "正在处理其他同步任务，请稍后再试";
fn source(db: &Database, id: &str) -> Result<Source> {
    db.sync_sources()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "同步源不存在".into())
}

fn status(db: &Database, state: &SyncManager) -> Result<Status> {
    let mut sources = db.sync_sources().map_err(|e| e.to_string())?;
    for item in &mut sources {
        item.connected = state.credentials(item).is_ok();
    }
    Ok(Status {
        sources,
        backups: db.sync_backups().map_err(|e| e.to_string())?,
        can_scan_qr: cfg!(mobile),
    })
}

async fn worker<T: Send + 'static>(
    app: AppHandle,
    task: impl FnOnce(&Database, &SyncManager) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<SyncManager>();
        let _guard = manager.operation.try_lock().map_err(|_| BUSY)?;
        task(app.state::<AppStorage>().database(), &manager)
    })
    .await
    .map_err(|_| "同步任务意外结束")?
}

#[tauri::command]
pub async fn library_sync_status(app: AppHandle) -> Result<Status> {
    worker(app, status).await
}

#[tauri::command]
pub async fn browse_webdav_directory(
    app: AppHandle,
    request: remote::BrowseRequest,
) -> Result<remote::Directory> {
    worker(app, move |_, _| {
        tauri::async_runtime::block_on(remote::browse(request))
    })
    .await
}

#[tauri::command]
pub async fn configure_library_sync(app: AppHandle, request: Configure) -> Result<Status> {
    worker(app, move |db, state| {
        let adding = matches!(request, Configure::Add { .. });
        let (id, config, credentials, create_folder) = match request {
            Configure::Add {
                create_folder,
                config,
                credentials,
            } => (
                Uuid::new_v4().simple().to_string(),
                config,
                credentials,
                create_folder,
            ),
            Configure::Renew { id, credentials } => {
                let config = source(db, &id)?.config;
                (id, config, credentials, false)
            }
            Configure::Automatic { id, enabled } => {
                let item = source(db, &id)?;
                if enabled {
                    state.credentials(&item)?;
                }
                db.set_automatic(&id, enabled).map_err(|e| e.to_string())?;
                return status(db, state);
            }
            Configure::Remove { id } => {
                db.remove_source(&id).map_err(|e| e.to_string())?;
                return status(db, state);
            }
        };
        config.validate(&credentials)?;
        let sealed = vault::seal(&state.key_path, &id, &config, &credentials)?;
        tauri::async_runtime::block_on(async {
            if create_folder {
                return remote::prepare_directory(&config, &credentials).await;
            }
            let adapter = remote::connect(&config, &credentials)?;
            adapter.list().await.map(|_| ())
        })?;
        if adding {
            db.insert_sync_sources([(id.as_str(), &config, sealed.as_slice())])
                .map_err(|e| e.to_string())?;
        } else {
            let sources = status(db, state)?.sources;
            let first_connection = !sources.iter().any(|item| item.automatic || item.connected);
            db.renew_sync_source(&id, &sealed, first_connection)
                .map_err(|e| e.to_string())?;
        }
        status(db, state)
    })
    .await
}

#[tauri::command]
pub async fn run_library_sync(app: AppHandle, request: Run) -> Result<Outcome> {
    let outcome = worker(app.clone(), move |db, state| {
        let source = source(db, &request.id)?;
        let session = state.credentials(&source)?;
        source.config.validate(&session)?;
        tauri::async_runtime::block_on(async {
            tokio::time::timeout(Duration::from_secs(300), async {
                let adapter = remote::connect(&source.config, &session)?;
                engine::run(db, &source, adapter.as_ref(), request).await
            })
            .await
            .map_err(|_| "同步超时，请稍后重试")?
        })
    })
    .await?;
    if matches!(
        outcome,
        Outcome::Done {
            settings_changed: true,
            ..
        }
    ) {
        refresh_native_settings(&app);
    }
    Ok(outcome)
}

fn refresh_native_settings(app: &AppHandle) {
    if let Ok(settings) = app.state::<AppStorage>().get_app_settings() {
        crate::app_settings::apply_native_settings(app, &settings);
    }
}

#[tauri::command]
pub async fn restore_library_backup(app: AppHandle, id: i64) -> Result<Status> {
    let restored = worker(app.clone(), move |db, state| {
        db.restore_backup(id).map_err(|e| e.to_string())?;
        status(db, state)
    })
    .await?;
    refresh_native_settings(&app);
    Ok(restored)
}
