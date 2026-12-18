use super::*;
use serde_json::{Value, json};
use std::path::Path;

const OLD_PASSWORD: &str = "example-old-device";
const NEW_PASSWORD: &str = "example-new-device";

fn database() -> Database {
    Database::open(Path::new(":memory:")).unwrap()
}

fn request(local_password: &str) -> ImportRequest {
    ImportRequest {
        device: "手机".into(),
        local_password: local_password.into(),
    }
}

fn example() -> Value {
    json!({"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"tester", "secret":"example-app-password"})
}

fn portable(value: Value) -> Portable {
    serde_json::from_value(value).unwrap()
}

fn config_bytes(sources: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"format": FORMAT, "version": VERSION, "sources": sources})).unwrap()
}

#[test]
fn each_provider_transfers_only_its_connection_fields() {
    for expected in [
        example(),
        json!({"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"tester", "secret":"example-app-password", "folder":"/我的音乐"}),
        json!({"kind":"s3", "endpoint":"https://example.org", "bucket":"music", "region":"us-east-1",
            "folder":"prefix", "account":"access-key", "secret":"secret-key", "pathStyle":true}),
    ] {
        let (config, auth) = portable(expected.clone()).into_source("电脑").unwrap();
        let record = Portable::new(&config, &auth);
        assert_eq!(serde_json::to_value(record).unwrap(), expected);
    }
}

#[test]
fn plain_json_transfers_only_connection_fields_and_keeps_device_state_local() {
    let old = database();
    let manager = SyncManager::default();
    let (mut config, auth) = portable(example()).into_source("原设备").unwrap();
    config.label = "原设备名称".into();
    let sealed = vault::seal("original", &config, OLD_PASSWORD, &auth).unwrap();
    old.save_source("original", &config, Some(sealed)).unwrap();
    let library = old.sync_archive().unwrap();
    old.commit_sync(&library, &library, "original", "old-revision")
        .unwrap();
    old.set_automatic("original", true).unwrap();
    let ids = ["original".into()];
    assert!(export_bytes(&old, &manager, &ids).is_err());
    manager
        .credentials
        .lock()
        .unwrap()
        .insert("original".into(), Arc::new(auth));
    let file = export_bytes(&old, &manager, &ids).unwrap();
    let payload: Value = serde_json::from_slice(&file).unwrap();
    assert_eq!(
        payload,
        json!({"format":"StrMusic.sync-config", "version":1, "sources":[example()]})
    );

    let new = database();
    let state = SyncManager::default();
    let before = new.sync_archive().unwrap();
    let data = read_config(file.as_slice()).unwrap();
    let result = install(&new, &state, data, request(NEW_PASSWORD)).unwrap();
    assert_eq!((result.imported, result.skipped), (1, 0));
    let source = &result.status.sources[0];
    assert!(source.remembered && source.unlocked && !source.automatic);
    assert_eq!(source.config.device, "手机");
    assert_eq!(source.config.label, "WebDAV");
    assert_ne!(source.id, "original");
    assert!(source.synced_at.is_none());
    assert!(new.sync_base(&source.id).unwrap().is_none());
    assert!(result.status.backups.is_empty());
    assert_eq!(new.sync_archive().unwrap(), before);
    let sealed = new.sync_secret(&source.id).unwrap();
    let auth = vault::open(&source.id, &source.config, NEW_PASSWORD, sealed.clone()).unwrap();
    assert_eq!(auth.secret, "example-app-password");

    new.commit_sync(&before, &before, &source.id, "new-revision")
        .unwrap();
    new.set_automatic(&source.id, true).unwrap();
    let repeated = install(
        &new,
        &state,
        read_config(file.as_slice()).unwrap(),
        request(""),
    )
    .unwrap();
    assert_eq!((repeated.imported, repeated.skipped), (0, 1));
    assert_eq!(repeated.status.sources.len(), 1);
    assert!(repeated.status.sources[0].automatic);
    assert_eq!(
        new.sync_base(&source.id).unwrap().unwrap().0,
        "new-revision"
    );
    assert_eq!(new.sync_secret(&source.id).unwrap(), sealed);
}

#[test]
fn session_only_batch_distinguishes_accounts_and_skips_duplicates() {
    let file = config_bytes(json!([
        {"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"tester", "folder":"/音乐", "secret":"first"},
        {"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"other", "folder":"/音乐", "secret":"second"},
        {"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"tester", "folder":"/StrMusic-v1", "secret":"first"},
        example()
    ]));
    let db = database();
    let state = SyncManager::default();
    let result = install(
        &db,
        &state,
        read_config(file.as_slice()).unwrap(),
        request(""),
    )
    .unwrap();
    assert_eq!((result.imported, result.skipped), (3, 1));
    let sources = result.status.sources;
    assert!(sources.iter().all(|s| !s.remembered && s.unlocked));
    assert_ne!(sources[0].config.label, sources[1].config.label);
    let restarted = status(&db, &SyncManager::default()).unwrap();
    assert!(restarted.sources.iter().all(|s| !s.unlocked));
}

#[test]
fn rejects_unknown_fields_bad_files_and_out_of_range_selections() {
    let mut value = example();
    value["localPassword"] = json!("forbidden");
    assert!(serde_json::from_value::<Portable>(value).is_err());
    let mut value = example();
    value["folder"] = json!("unused");
    assert!(portable(value).into_source("phone").is_err());
    assert_eq!(
        read_config(std::io::repeat(0)).err().as_deref(),
        Some(TOO_LARGE)
    );
    for file in [
        json!({"format":"other", "version":1, "sources":[example()]}),
        json!({"format":FORMAT, "version":2, "sources":[example()]}),
        json!({"format":FORMAT, "version":1, "sources":[]}),
        json!({"format":FORMAT, "version":1, "sources":vec![example(); MAX_SOURCES+1]}),
        json!({"format":FORMAT, "version":1, "sources":[example()], "localPassword":"extra"}),
        json!({"format":FORMAT, "version":1, "sources":[{"kind":"unknown"}]}),
    ] {
        assert!(read_config(file.to_string().as_bytes()).is_err());
    }
    let db = database();
    let state = SyncManager::default();
    for ids in [
        vec![],
        vec!["a".into(), "a".into()],
        (0..=MAX_SOURCES).map(|i| i.to_string()).collect(),
    ] {
        assert!(export_bytes(&db, &state, &ids).is_err());
    }
}

#[test]
fn invalid_entry_or_database_failure_rolls_back_the_entire_batch() {
    let db = database();
    let state = SyncManager::default();
    let mut bad = example();
    bad["endpoint"] = json!("https://127.0.0.1/private");
    let file = config_bytes(json!([example(), bad]));
    let sources = read_config(file.as_slice()).unwrap();
    assert!(install(&db, &state, sources, request("")).is_err());
    assert!(db.sync_sources().unwrap().is_empty());
    assert!(state.credentials.lock().unwrap().is_empty());
    let (config, _) = portable(example()).into_source("phone").unwrap();
    let repeated = [("same", &config, None), ("same", &config, None)];
    assert!(db.insert_sync_sources(repeated).is_err());
    assert!(db.sync_sources().unwrap().is_empty());
}
