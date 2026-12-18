use super::*;

fn release(tag: &str, names: &[&str]) -> Release {
    Release {
        tag_name: tag.into(),
        draft: false,
        prerelease: false,
        assets: names
            .iter()
            .map(|name| Asset {
                name: name.to_string(),
                state: "uploaded".into(),
                size: 42,
                digest: Some(format!("sha256:{}", "a".repeat(64))),
            })
            .collect(),
    }
}

#[test]
fn checks_only_newer_stable_versions() {
    let check = |data| update_info(data, &Version::new(0, 0, 9), "macos", "aarch64");
    assert!(check(release("v0.0.10", &[])).unwrap().available);
    assert!(!check(release("v0.0.9", &[])).unwrap().available);
    assert!(!check(release("v0.0.8", &[])).unwrap().available);
    for tag in ["v1.2.3-beta.1", "v1.2.3+test", "v1.2.3/..", "1.2.3"] {
        assert!(check(release(tag, &[])).is_err());
    }
    let mut data = release("v1.0.0", &[]);
    data.draft = true;
    assert!(check(data).is_err());
    let mut data = release("v1.0.0", &[]);
    data.prerelease = true;
    assert!(check(data).is_err());
}

#[test]
fn selects_only_current_platform_and_prefers_the_smaller_android_package() {
    let names = [
        "StrMusic-universal.apk",
        "StrMusic-arm64-v8a.apk",
        "StrMusic_0.0.2_aarch64.dmg",
        "StrMusic_0.0.2_x64.dmg",
        "StrMusic_0.0.2_x64-setup.exe",
        "StrMusic_0.0.2_x64_en-US.msi",
        "StrMusic_0.0.2_arm64-setup.exe",
        "StrMusic_0.0.2_arm64_en-US.msi",
        "StrMusic_0.0.2_amd64.AppImage",
        "StrMusic_0.0.2_amd64.deb",
        "StrMusic-0.0.2-1.x86_64.rpm",
        "StrMusic_0.0.1_x64.dmg",
        "../StrMusic-arm64-v8a.apk",
    ];
    let packages = |os, arch| {
        update_info(release("v0.0.2", &names), &Version::new(0, 0, 1), os, arch)
            .unwrap()
            .packages
            .into_iter()
            .map(|p| p.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(packages("android", "aarch64"), [names[1], names[0]]);
    assert_eq!(packages("android", "arm"), names[..1]);
    assert_eq!(packages("macos", "aarch64"), names[2..3]);
    assert_eq!(packages("macos", "x86_64"), names[3..4]);
    assert_eq!(packages("windows", "x86_64"), names[4..6]);
    assert_eq!(packages("windows", "aarch64"), names[6..8]);
    assert_eq!(packages("linux", "x86_64"), names[8..11]);
    assert!(packages("linux", "aarch64").is_empty());
    assert!(packages("ios", "aarch64").is_empty());
}

#[test]
fn missing_digest_or_invalid_size_prevents_download() {
    let mut data = release(
        "v0.0.2",
        &["StrMusic-arm64-v8a.apk", "StrMusic-universal.apk"],
    );
    data.assets[0].digest = None;
    data.assets[1].size = MAX_PACKAGE + 1;
    let info = update_info(data, &Version::new(0, 0, 1), "android", "aarch64").unwrap();
    assert!(info.available);
    assert!(info.packages.is_empty());
}

#[test]
fn restricts_redirects_to_the_release_and_github_asset_hosts() {
    let allowed = |url| allowed_redirect(&Url::parse(url).unwrap());
    assert!(allowed(
        "https://github.com/StreadChou/StrMusic/releases/download/v1.0.0/strmusic-update.json"
    ));
    assert!(allowed("https://release-assets.githubusercontent.com/file"));
    assert!(!allowed("http://release-assets.githubusercontent.com/file"));
    assert!(!allowed(
        "https://github.com/other/repo/releases/download/v1.0.0/file"
    ));
    assert!(!allowed(
        "https://release-assets.githubusercontent.com.example.org/file"
    ));
}

#[test]
#[ignore = "requires GitHub and downloads a real release package"]
fn downloads_verified_public_release() {
    tauri::async_runtime::block_on(async {
        let latest = latest_release().await.unwrap();
        let release = match std::env::var_os("STRMUSIC_TEST_MANIFEST") {
            Some(path) => {
                let manifest: Release =
                    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                assert_eq!(latest.tag_name, manifest.tag_name);
                manifest
            }
            None => latest,
        };
        let info = update_info(release, &Version::new(0, 0, 0), consts::OS, consts::ARCH).unwrap();
        let package = &info.packages[0];
        let cache = tempfile::tempdir().unwrap();
        let progress = Channel::new(|_| Ok(()));
        let file = download::fetch(cache.path().to_owned(), package, &info.version, &progress)
            .await
            .unwrap();
        assert_eq!(file.metadata().unwrap().len(), package.size);
        drop(file);
        assert_eq!(cache.path().read_dir().unwrap().count(), 0);
    });
}
