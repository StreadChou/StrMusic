use super::{
    BUSY, Credentials, Database, Kind, Result, SourceConfig, Status, SyncManager, remote, status,
    vault, worker,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::{Read, Write},
    sync::Arc,
};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_fs::{FsExt, OpenOptions};
use uuid::Uuid;

pub(crate) mod qr;
#[cfg(test)]
mod tests;

const FORMAT: &str = "StrMusic.sync-config";
const VERSION: u8 = 1;
const MAX_FILE: usize = 1024 * 1024;
const MAX_SOURCES: usize = 32;
const INVALID: &str = "请选择有效的 StrMusic 同步配置文件";
const TOO_LARGE: &str = "同步配置文件超过 1 MiB，请分批导出";

// Keep the transfer format independent of SQLite and the device's credential vault.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Portable {
    kind: Kind,
    endpoint: String,
    account: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    folder: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    bucket: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    region: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    path_style: bool,
    secret: String,
}

impl Portable {
    fn new(config: &SourceConfig, auth: &Credentials) -> Self {
        Self {
            kind: config.kind,
            endpoint: config.endpoint.clone(),
            account: config.account.clone(),
            folder: config.folder.clone(),
            bucket: config.bucket.clone(),
            region: config.region.clone(),
            path_style: config.path_style,
            secret: auth.secret.clone(),
        }
    }

    fn into_source(self, device: &str) -> Result<(SourceConfig, Credentials)> {
        let label = match self.kind {
            Kind::Webdav => "WebDAV",
            Kind::S3 => "S3 协议",
        };
        let config = SourceConfig {
            kind: self.kind,
            label: label.into(),
            device: device.into(),
            endpoint: self.endpoint,
            account: self.account,
            folder: self.folder,
            bucket: self.bucket,
            region: self.region,
            path_style: self.path_style,
        };
        let auth = Credentials {
            secret: self.secret,
        };
        config.validate(&auth)?;
        Ok((config, auth))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    format: String,
    version: u8,
    sources: Vec<Portable>,
}

fn selected_sources(db: &Database, state: &SyncManager, ids: &[String]) -> Result<ConfigFile> {
    if !(1..=MAX_SOURCES).contains(&ids.len())
        || ids.iter().collect::<HashSet<_>>().len() != ids.len()
    {
        return Err("每次请选择 1 至 32 个同步源".into());
    }
    let sources = db.sync_sources().map_err(|e| e.to_string())?;
    let sessions = state.credentials.lock().map_err(|_| BUSY)?;
    let mut entries = Vec::with_capacity(ids.len());
    for id in ids {
        let source = sources
            .iter()
            .find(|s| s.id == *id)
            .ok_or("同步源已移除，请重新选择")?;
        let session = sessions.get(id).ok_or("请先解锁或连接所选的同步源")?;
        source.config.validate(session)?;
        entries.push(Portable::new(&source.config, session));
    }
    Ok(ConfigFile {
        format: FORMAT.into(),
        version: VERSION,
        sources: entries,
    })
}

fn export_bytes(db: &Database, state: &SyncManager, ids: &[String]) -> Result<Vec<u8>> {
    let file =
        serde_json::to_vec_pretty(&selected_sources(db, state, ids)?).map_err(|_| INVALID)?;
    if file.len() > MAX_FILE {
        return Err(TOO_LARGE.into());
    }
    Ok(file)
}

fn read_config(reader: impl Read) -> Result<Vec<Portable>> {
    let mut file = Vec::new();
    reader
        .take((MAX_FILE + 1) as u64)
        .read_to_end(&mut file)
        .map_err(|_| "读取配置文件失败")?;
    if file.len() > MAX_FILE {
        return Err(TOO_LARGE.into());
    }
    let config: ConfigFile = serde_json::from_slice(&file).map_err(|_| INVALID)?;
    if config.format != FORMAT || !(1..=MAX_SOURCES).contains(&config.sources.len()) {
        return Err(INVALID.into());
    }
    if config.version != VERSION {
        return Err("配置文件版本不匹配，请检查 StrMusic 版本".into());
    }
    Ok(config.sources)
}

#[derive(Serialize)]
pub struct ImportResult {
    status: Status,
    imported: usize,
    skipped: usize,
}

fn same_target(a: &SourceConfig, b: &SourceConfig) -> bool {
    if a.kind == Kind::Webdav && b.kind == Kind::Webdav {
        return a.account == b.account
            && remote::directory_url(&a.endpoint, &a.folder).ok()
                == remote::directory_url(&b.endpoint, &b.folder).ok();
    }
    a.kind == b.kind
        && a.account == b.account
        && a.folder == b.folder
        && a.endpoint.trim_end_matches('/') == b.endpoint.trim_end_matches('/')
        && a.bucket == b.bucket
        && a.region == b.region
        && a.path_style == b.path_style
}

fn install(
    db: &Database,
    state: &SyncManager,
    entries: Vec<Portable>,
    request: ImportRequest,
) -> Result<ImportResult> {
    let total = entries.len();
    let existing = db.sync_sources().map_err(|e| e.to_string())?;
    let mut labels: HashSet<_> = existing.iter().map(|s| s.config.label.clone()).collect();
    let mut sessions = state.credentials.lock().map_err(|_| BUSY)?;
    let mut additions = Vec::new();
    for entry in entries {
        let (mut config, auth) = entry.into_source(request.device.trim())?;
        if existing.iter().any(|s| same_target(&config, &s.config))
            || additions
                .iter()
                .any(|s: &Addition| same_target(&config, &s.config))
        {
            continue;
        }
        let base = config.label.clone();
        let mut n = 2;
        while !labels.insert(config.label.clone()) {
            config.label = format!("{base} {n}");
            n += 1;
        }
        let id = Uuid::new_v4().simple().to_string();
        let sealed = if request.local_password.is_empty() {
            None
        } else {
            Some(vault::seal(&id, &config, &request.local_password, &auth)?)
        };
        additions.push(Addition {
            id,
            config,
            sealed,
            credentials: auth,
        });
    }
    let imported = additions.len();
    db.insert_sync_sources(
        additions
            .iter()
            .map(|s| (s.id.as_str(), &s.config, s.sealed.as_deref())),
    )
    .map_err(|e| e.to_string())?;
    for source in additions {
        sessions.insert(source.id, Arc::new(source.credentials));
    }
    drop(sessions);
    Ok(ImportResult {
        status: status(db, state)?,
        imported,
        skipped: total - imported,
    })
}

struct Addition {
    id: String,
    config: SourceConfig,
    sealed: Option<Vec<u8>>,
    credentials: Credentials,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportRequest {
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportRequest {
    device: String,
    local_password: String,
}

fn with_file<T>(
    app: &AppHandle,
    path: FilePath,
    options: OpenOptions,
    action: impl FnOnce(std::fs::File) -> Result<T>,
) -> Result<T> {
    let result = app
        .fs()
        .open(path.clone(), options)
        .map_err(|_| "无法访问所选文件，请检查读写权限".to_owned())
        .and_then(action);
    #[cfg(target_os = "ios")]
    let _ = app.fs().stop_accessing_security_scoped_resource(path);
    result
}

#[tauri::command]
pub async fn export_sync_config(app: AppHandle, request: ExportRequest) -> Result<bool> {
    worker(app.clone(), move |db, state| {
        let bytes = export_bytes(db, state, &request.ids)?;
        let path = app
            .dialog()
            .file()
            .set_title("导出同步配置")
            .set_file_name("StrMusic-sync.json")
            .add_filter("StrMusic 同步配置", &["json"])
            .blocking_save_file();
        let Some(path) = path else {
            return Ok(false);
        };
        if let Some(file) = path.as_path()
            && (!file
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                || file.is_symlink())
        {
            return Err("请选择 .json 文件保存同步配置".into());
        }
        let mut options = OpenOptions::new();
        options.read(false).write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        with_file(&app, path, options, |mut file| {
            file.write_all(&bytes)
                .and_then(|_| file.flush())
                .map_err(|_| "写入同步配置失败，请检查可用空间和文件权限")?;
            Ok(true)
        })
    })
    .await
}

#[tauri::command]
pub async fn import_sync_config(
    app: AppHandle,
    request: ImportRequest,
) -> Result<Option<ImportResult>> {
    worker(app.clone(), move |db, state| {
        let path = app
            .dialog()
            .file()
            .set_title("导入同步配置")
            .add_filter("StrMusic 同步配置", &["json"])
            .blocking_pick_file();
        let Some(path) = path else {
            return Ok(None);
        };
        let mut options = OpenOptions::new();
        options.read(true);
        let entries = with_file(&app, path, options, read_config)?;
        install(db, state, entries, request).map(Some)
    })
    .await
}
