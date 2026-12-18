use super::{NETWORK, Package, RELEASES, Result, client};
use ring::digest::{Context, SHA256};
use serde::Serialize;
use std::{
    fs::File,
    io::{self, Seek, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_dialog::DialogExt;
use tokio::io::{AsyncWriteExt, BufWriter};

const STORAGE: &str = "无法写入安装包，请检查剩余空间和文件权限";
const CORRUPT: &str = "安装包大小或 SHA-256 校验失败，请重新检查更新";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Cancelled,
    Saved,
}

fn verify(package: &Package, size: u64, hash: Context) -> Result<()> {
    let actual: String = hash
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if size != package.size || actual != package.sha256 {
        return Err(CORRUPT.into());
    }
    Ok(())
}

pub(super) async fn fetch(
    cache: PathBuf,
    package: &Package,
    version: &str,
    progress: &Channel<u8>,
) -> Result<File> {
    let file = tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&cache)?;
        tempfile::tempfile_in(cache)
    })
    .await
    .map_err(|_| STORAGE)?
    .map_err(|_| STORAGE)?;
    let mut output = BufWriter::with_capacity(128 * 1024, tokio::fs::File::from_std(file));
    let mut response = client()?
        .get(format!("{RELEASES}/download/v{version}/{}", package.name))
        .timeout(Duration::from_secs(15 * 60))
        .send()
        .await
        .map_err(|_| NETWORK)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err("无法获取安装包，请重新检查更新或查看 GitHub 发布页".into());
    }
    if response
        .content_length()
        .is_some_and(|len| len != package.size)
    {
        return Err(CORRUPT.into());
    }
    let mut hash = Context::new(&SHA256);
    let mut size = 0_u64;
    let mut last = 0;
    while let Some(chunk) = response.chunk().await.map_err(|_| "下载中断，请重试")? {
        size += chunk.len() as u64;
        if size > package.size {
            return Err(CORRUPT.into());
        }
        hash.update(&chunk);
        output.write_all(&chunk).await.map_err(|_| STORAGE)?;
        let percent = (size * 100 / package.size).min(99) as u8;
        if percent > last {
            progress.send(percent).map_err(|_| "下载窗口已关闭")?;
            last = percent;
        }
    }
    verify(package, size, hash)?;
    output.flush().await.map_err(|_| STORAGE)?;
    Ok(output.into_inner().into_std().await)
}

fn save_path(input: &mut File, path: &Path, extension: &str) -> Result<()> {
    if path.is_symlink()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(format!("请选择 .{extension} 文件保存安装包"));
    }
    let mut output =
        tempfile::NamedTempFile::new_in(path.parent().ok_or(STORAGE)?).map_err(|_| STORAGE)?;
    io::copy(input, &mut output).map_err(|_| STORAGE)?;
    output.flush().map_err(|_| STORAGE)?;
    output.persist(path).map_err(|_| STORAGE)?;
    Ok(())
}

pub(super) fn save(app: &AppHandle, mut file: File, name: &str) -> Result<Outcome> {
    let (_, extension) = name.rsplit_once('.').ok_or(STORAGE)?;
    let Some(path) = app
        .dialog()
        .file()
        .set_title("保存 StrMusic 更新")
        .set_file_name(name)
        .add_filter("StrMusic 安装包", &[extension])
        .blocking_save_file()
    else {
        return Ok(Outcome::Cancelled);
    };
    file.rewind().map_err(|_| STORAGE)?;
    if let Some(path) = path.as_path() {
        save_path(&mut file, path, extension)?;
    } else {
        #[cfg(target_os = "android")]
        {
            use tauri_plugin_fs::{FsExt, OpenOptions};
            let mut options = OpenOptions::new();
            options.read(false).write(true).create(true).truncate(true);
            let mut output = app.fs().open(path, options).map_err(|_| STORAGE)?;
            io::copy(&mut file, &mut output).map_err(|_| STORAGE)?;
            output.flush().map_err(|_| STORAGE)?;
        }
        #[cfg(not(target_os = "android"))]
        return Err(STORAGE.into());
    }
    Ok(Outcome::Saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated_or_changed_installers() {
        let package = Package {
            name: "StrMusic-arm64-v8a.apk".into(),
            label: "ARM64 APK",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        let mut hash = Context::new(&SHA256);
        hash.update(b"abc");
        assert!(verify(&package, 3, hash.clone()).is_ok());
        assert!(verify(&package, 2, hash).is_err());
        let mut changed = Context::new(&SHA256);
        changed.update(b"abb");
        assert!(verify(&package, 3, changed).is_err());
    }

    #[test]
    fn saves_only_to_the_selected_package_type() {
        let dir = tempfile::tempdir().unwrap();
        let mut input = tempfile::tempfile().unwrap();
        input.write_all(b"installer").unwrap();
        input.rewind().unwrap();
        let wrong = dir.path().join("config.json");
        std::fs::write(&wrong, b"keep").unwrap();
        assert!(save_path(&mut input, &wrong, "dmg").is_err());
        assert_eq!(std::fs::read(wrong).unwrap(), b"keep");
        let correct = dir.path().join("update.dmg");
        save_path(&mut input, &correct, "dmg").unwrap();
        assert_eq!(std::fs::read(correct).unwrap(), b"installer");
    }
}
