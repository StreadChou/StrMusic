use super::{ExportRequest, Result, selected_sources, worker};
use qrcodegen::{QrCode, QrCodeEcc, QrSegment};
use serde::Serialize;
use std::fmt::Write;
use tauri::AppHandle;

// Version 40-L in byte mode, including the UTF-8 ECI segment.
const MAX_BYTES: usize = 2952;
const DENSE_VERSION: u8 = 15;

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Preview {
    Ready {
        size: i32,
        path: String,
        dense: bool,
    },
    TooLong,
}

fn preview(bytes: &[u8]) -> Preview {
    if bytes.len() > MAX_BYTES {
        return Preview::TooLong;
    }
    let segments = [QrSegment::make_eci(26), QrSegment::make_bytes(bytes)];
    let Ok(code) = QrCode::encode_segments(&segments, QrCodeEcc::Medium)
        .or_else(|_| QrCode::encode_segments(&segments, QrCodeEcc::Low))
    else {
        return Preview::TooLong;
    };
    let size = code.size();
    let mut path = String::new();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            if !code.get_module(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < size && code.get_module(x, y) {
                x += 1;
            }
            let _ = write!(path, "M{start} {y}H{x}v1H{start}z");
        }
    }
    Preview::Ready {
        size,
        path,
        dense: code.version().value() >= DENSE_VERSION,
    }
}

#[tauri::command]
pub async fn export_sync_qr(app: AppHandle, request: ExportRequest) -> Result<Preview> {
    worker(app, move |db, state| {
        let config = selected_sources(db, state, &request.ids)?;
        let bytes = serde_json::to_vec(&config).map_err(|_| "无法生成同步配置二维码")?;
        Ok(preview(&bytes))
    })
    .await
}

#[cfg(any(mobile, test))]
fn read_scan(text: &str) -> Result<Vec<super::Portable>> {
    if text.len() > MAX_BYTES {
        return Err("二维码内容过长，请使用配置文件导入".into());
    }
    super::read_config(text.as_bytes()).map_err(|_| "请扫描 StrMusic 导出的同步配置二维码".into())
}

#[cfg(mobile)]
pub(crate) mod mobile {
    use super::super::{ImportRequest, ImportResult, install};
    use super::*;
    use serde::Deserialize;
    use tauri::{
        Manager, Wry,
        plugin::{Builder, PluginHandle, TauriPlugin},
    };

    #[cfg(target_os = "ios")]
    tauri::ios_plugin_binding!(init_sync_scanner);

    struct Scanner(PluginHandle<Wry>);

    pub(crate) fn scanner_plugin() -> TauriPlugin<Wry> {
        Builder::new("sync-scanner")
            .setup(|app, api| {
                #[cfg(target_os = "android")]
                let handle =
                    api.register_android_plugin("com.stread.strmusic", "SyncScannerPlugin")?;
                #[cfg(target_os = "ios")]
                let handle = api.register_ios_plugin(init_sync_scanner)?;
                app.manage(Scanner(handle));
                Ok(())
            })
            .build()
    }

    #[derive(Deserialize)]
    #[serde(tag = "state", rename_all = "camelCase")]
    enum Scan {
        Read { content: String },
        Cancelled,
        Denied,
        Timeout,
        Unavailable,
    }

    #[tauri::command]
    pub async fn scan_sync_qr(
        app: AppHandle,
        request: ImportRequest,
    ) -> Result<Option<ImportResult>> {
        worker(app.clone(), move |db, state| {
            let scanner = app.state::<Scanner>();
            let result = scanner
                .0
                .run_mobile_plugin::<Scan>("scan", serde_json::json!({}))
                .map_err(|_| "无法启动扫码，请重试或使用文件导入")?;
            match result {
                Scan::Read { content } => {
                    install(db, state, read_scan(&content)?, request).map(Some)
                }
                Scan::Cancelled => Ok(None),
                Scan::Denied => Err("请在系统设置中允许 StrMusic 使用相机，或使用文件导入".into()),
                Scan::Timeout => Err("扫码超时，请重新扫码或使用文件导入".into()),
                Scan::Unavailable => Err("相机不可用，请使用文件导入".into()),
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_warns_for_dense_codes_and_never_truncates_oversize_payloads() {
        assert!(matches!(
            preview(&[b'x'; 190]),
            Preview::Ready { dense: false, .. }
        ));
        assert!(matches!(
            preview(&[b'x'; 560]),
            Preview::Ready { dense: true, .. }
        ));
        assert!(matches!(
            preview(&[b'x'; MAX_BYTES]),
            Preview::Ready {
                size: 177,
                dense: true,
                ..
            }
        ));
        assert!(matches!(preview(&[b'x'; MAX_BYTES + 1]), Preview::TooLong));
        assert!(matches!(
            preview("歌".repeat(1000).as_bytes()),
            Preview::TooLong
        ));
    }

    #[test]
    fn scan_accepts_only_strmusic_configuration() {
        let text = r#"{"format":"StrMusic.sync-config","version":1,"sources":[{"kind":"webdav","endpoint":"https://example.org/dav/","account":"a","folder":"/音乐/Library","secret":"example"}]}"#;
        let entries = read_scan(text).unwrap();
        assert_eq!(entries[0].folder, "/音乐/Library");
        assert!(read_scan("https://example.org").is_err());
        assert!(read_scan(&text.replace("StrMusic.sync-config", "other")).is_err());
        assert!(read_scan(&text.replace("example", &"a".repeat(MAX_BYTES))).is_err());
    }
}
