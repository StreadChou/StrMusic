use super::*;
use serde_json::{Value, json};
use std::path::Path;

fn database() -> Database {
    Database::open(Path::new(":memory:")).unwrap()
}

fn request() -> ImportRequest {
    ImportRequest {
        device: "手机".into(),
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
    let dir = tempfile::tempdir().unwrap();
    let manager = SyncManager::new(dir.path().join("old.key"));
    let (mut config, auth) = portable(example()).into_source("原设备").unwrap();
    config.label = "原设备名称".into();
    let sealed = vault::seal(&manager.key_path, "original", &config, &auth).unwrap();
    old.insert_sync_sources([("original", &config, sealed.as_slice())])
        .unwrap();
    let library = old.sync_archive().unwrap();
    old.commit_sync(&library, &library, "original", "old-revision")
        .unwrap();
    old.set_automatic("original", true).unwrap();
    let ids = ["original".into()];
    let state = SyncManager::new(dir.path().join("new.key"));
    assert!(export_bytes(&old, &state, &ids).is_err());
    let file = export_bytes(&old, &manager, &ids).unwrap();
    let payload: Value = serde_json::from_slice(&file).unwrap();
    assert_eq!(
        payload,
        json!({"format":"StrMusic.sync-config", "version":1, "sources":[example()]})
    );

    let new = database();
    let before = new.sync_archive().unwrap();
    let data = read_config(file.as_slice()).unwrap();
    let result = install(&new, &state, data, request()).unwrap();
    assert_eq!((result.imported, result.skipped), (1, 0));
    let source = &result.status.sources[0];
    assert!(source.connected && source.automatic);
    assert_eq!(source.config.device, "手机");
    assert_eq!(source.config.label, "WebDAV");
    assert_ne!(source.id, "original");
    assert!(source.synced_at.is_none());
    assert!(new.sync_base(&source.id).unwrap().is_none());
    assert!(result.status.backups.is_empty());
    assert_eq!(new.sync_archive().unwrap(), before);
    let auth = state.credentials(source).unwrap();
    let status_json = serde_json::to_string(&result.status).unwrap();
    assert!(!status_json.contains("sealed") && !status_json.contains("example-app-password"));
    assert_eq!(auth.secret, "example-app-password");

    new.commit_sync(&before, &before, &source.id, "new-revision")
        .unwrap();
    new.set_automatic(&source.id, true).unwrap();
    let repeated = install(
        &new,
        &state,
        read_config(file.as_slice()).unwrap(),
        request(),
    )
    .unwrap();
    assert_eq!((repeated.imported, repeated.skipped), (0, 1));
    assert_eq!(repeated.status.sources.len(), 1);
    assert!(repeated.status.sources[0].automatic);
    assert_eq!(
        new.sync_base(&source.id).unwrap().unwrap().0,
        "new-revision"
    );
    assert_eq!(repeated.status.sources[0].sealed, source.sealed);
}

#[test]
fn batch_persists_credentials_and_enables_only_the_first_source() {
    let file = config_bytes(json!([
        {"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"tester", "folder":"/音乐", "secret":"first"},
        {"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"other", "folder":"/音乐", "secret":"second"},
        {"kind":"webdav", "endpoint":"https://example.org/dav/", "account":"tester", "folder":"/StrMusic-v1", "secret":"first"},
        example()
    ]));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("strmusic.db");
    let db = Database::open(&path).unwrap();
    let state = SyncManager::new(dir.path().join("sync-device.key"));
    let result = install(
        &db,
        &state,
        read_config(file.as_slice()).unwrap(),
        request(),
    )
    .unwrap();
    assert_eq!((result.imported, result.skipped), (3, 1));
    let sources = result.status.sources;
    assert!(sources[0].automatic);
    assert!(sources.iter().skip(1).all(|s| !s.automatic));
    assert_ne!(sources[0].config.label, sources[1].config.label);
    drop(db);
    let db = Database::open(&path).unwrap();
    let state = SyncManager::new(dir.path().join("sync-device.key"));
    let restarted = status(&db, &state).unwrap();
    assert!(restarted.sources.iter().all(|s| s.connected));
    assert!(restarted.sources[0].automatic);
    assert_eq!(
        state.credentials(&restarted.sources[0]).unwrap().secret,
        "first"
    );
    db.set_automatic(&sources[1].id, true).unwrap();
    let switched = status(&db, &state).unwrap();
    assert!(!switched.sources[0].automatic && switched.sources[1].automatic);
    db.set_automatic(&sources[1].id, false).unwrap();
    assert!(
        status(&db, &state)
            .unwrap()
            .sources
            .iter()
            .all(|s| !s.automatic)
    );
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
    let dir = tempfile::tempdir().unwrap();
    let state = SyncManager::new(dir.path().join("sync-device.key"));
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
    let dir = tempfile::tempdir().unwrap();
    let state = SyncManager::new(dir.path().join("sync-device.key"));
    let mut bad = example();
    bad["endpoint"] = json!("https://127.0.0.1/private");
    let file = config_bytes(json!([example(), bad]));
    let sources = read_config(file.as_slice()).unwrap();
    assert!(install(&db, &state, sources, request()).is_err());
    assert!(db.sync_sources().unwrap().is_empty());
    let (config, _) = portable(example()).into_source("phone").unwrap();
    let repeated = [("same", &config, &[][..]), ("same", &config, &[][..])];
    assert!(db.insert_sync_sources(repeated).is_err());
    assert!(db.sync_sources().unwrap().is_empty());
}
