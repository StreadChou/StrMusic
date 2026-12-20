use super::{
    engine::{Decision, Mode},
    merge::Side,
    model::*,
    remote::{Files, Remote},
    *,
};
use crate::storage::{
    CreateUserPlaylistRequest, PlaybackSettings, SetMusicSourceOptionsRequest,
    ToggleLikedTrackRequest, UpdateAppSettingsRequest, UpdateUserPlaylistRequest, UserTrackInput,
};
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default, Clone)]
struct Memory(BTreeMap<String, Vec<u8>>);

#[derive(Default)]
struct Cloud(Mutex<Memory>);

#[async_trait]
impl Remote for Cloud {
    async fn list(&self) -> Result<Files> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .0
            .keys()
            .map(|k| (k.clone(), k.clone()))
            .collect())
    }
    async fn read(&self, key: &str, limit: usize) -> Result<Vec<u8>> {
        let memory = self.0.lock().unwrap();
        let data = memory.0.get(key).ok_or("missing")?;
        if data.len() > limit {
            return Err("size".into());
        }
        Ok(data.clone())
    }
    async fn write(&self, name: &str, data: Vec<u8>) -> Result<()> {
        assert!(self.0.lock().unwrap().0.insert(name.into(), data).is_none());
        Ok(())
    }
}

fn config() -> SourceConfig {
    SourceConfig {
        kind: Kind::Webdav,
        label: "test".into(),
        device: "desktop".into(),
        endpoint: "https://example.org/dav".into(),
        account: "user".into(),
        folder: String::new(),
        bucket: String::new(),
        region: String::new(),
        path_style: false,
    }
}
fn device() -> Database {
    let db = Database::open(Path::new(":memory:")).unwrap();
    db.insert_sync_sources([("id", &config(), &[][..])])
        .unwrap();
    db
}
fn toggle(db: &Database, id: &str) {
    db.toggle_liked_track(ToggleLikedTrackRequest {
        track: UserTrackInput {
            provider_id: "kg".into(),
            track_id: id.into(),
            title: id.into(),
            artist: String::new(),
            album: String::new(),
            duration_seconds: 100,
            cover: None,
            playback: Some(serde_json::json!({"hash":"track"})),
        },
    })
    .unwrap();
}
fn run(db: &Database, cloud: &Cloud, decision: Option<Decision>) -> Result<Outcome> {
    let source = source(db, "id").unwrap();
    tauri::async_runtime::block_on(engine::run(
        db,
        &source,
        cloud,
        Run {
            id: "id".into(),
            automatic: false,
            decision,
            history: false,
            restore: None,
        },
    ))
}
fn sync(db: &Database, cloud: &Cloud) {
    assert!(matches!(
        run(db, cloud, None).unwrap(),
        Outcome::Done { .. }
    ));
}

fn change_settings(db: &Database, enabled: Option<bool>, locale: Option<&str>) {
    db.update_app_settings(UpdateAppSettingsRequest {
        sync_settings: enabled,
        locale: locale.map(str::to_owned),
        ..Default::default()
    })
    .unwrap();
}

fn accept_merge(db: &Database, cloud: &Cloud) {
    let Outcome::Review {
        token, conflicts, ..
    } = run(db, cloud, None).unwrap()
    else {
        panic!("expected review")
    };
    assert!(conflicts.is_empty());
    let decision = Decision {
        token,
        mode: Mode::Merge,
        answers: vec![],
    };
    assert!(matches!(
        run(db, cloud, Some(decision)),
        Ok(Outcome::Done { .. })
    ));
}

#[test]
fn phones_share_preferences_while_desktops_keep_their_own_profile() {
    let cloud = Cloud::default();
    let phone = device().with_platform(Platform::Mobile);
    let pc = device().with_platform(Platform::Desktop);
    change_settings(&pc, None, Some("ja-JP"));
    sync(&pc, &cloud);
    change_settings(&phone, None, Some("zh-CN"));
    phone
        .update_app_settings(UpdateAppSettingsRequest {
            playback: Some(PlaybackSettings {
                power_save_blocker: false,
                media_device_id: "private-device".into(),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    sync(&phone, &cloud);
    let other = device().with_platform(Platform::Mobile);
    sync(&other, &cloud);
    let settings = other.get_app_settings().unwrap();
    assert_eq!(settings.locale, "zh-CN");
    assert!(!settings.playback.power_save_blocker);
    assert_eq!(settings.playback.media_device_id, "default");
    change_settings(&other, None, Some("ko-KR"));
    sync(&other, &cloud);
    sync(&pc, &cloud);
    sync(&phone, &cloud);
    assert_eq!(pc.get_app_settings().unwrap().locale, "ja-JP");
    assert_eq!(phone.get_app_settings().unwrap().locale, "ko-KR");
    assert_eq!(
        phone.get_app_settings().unwrap().playback.media_device_id,
        "private-device"
    );
    let pc2 = device().with_platform(Platform::Desktop);
    sync(&pc2, &cloud);
    assert_eq!(pc2.get_app_settings().unwrap().locale, "ja-JP");
}

#[test]
fn disabled_settings_preserve_remote_and_local_values_and_sync_scripts() {
    let cloud = Cloud::default();
    let a = device().with_platform(Platform::Mobile);
    let b = device().with_platform(Platform::Mobile);
    assert!(a.get_app_settings().unwrap().sync_settings);
    change_settings(&a, None, Some("zh-CN"));
    sync(&a, &cloud);
    sync(&b, &cloud);
    change_settings(&b, Some(false), Some("ko-KR"));
    change_settings(&a, None, Some("en-US"));
    let one = a.import_test_script("one");
    let two = a.import_test_script("two");
    a.set_music_source_enabled(one.id, false).unwrap();
    a.set_music_source_options(SetMusicSourceOptionsRequest {
        id: one.id,
        allowed_platforms: vec!["mg".into(), "kw".into()],
        auto_update: false,
    })
    .unwrap();
    a.reorder_music_sources(vec![two.id, one.id]).unwrap();
    sync(&a, &cloud);
    accept_merge(&b, &cloud);
    let sources = b.list_music_sources().unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].file_name.as_deref(), Some("two.js"));
    assert!(!sources[1].enabled);
    assert_eq!(sources[1].allowed_platforms, ["kw", "mg"]);
    assert_eq!(
        a.sync_archive().unwrap().scripts,
        b.sync_archive().unwrap().scripts
    );
    b.set_music_source_enabled(sources[1].id, true).unwrap();
    b.delete_music_source(sources[0].id).unwrap();
    sync(&b, &cloud);
    sync(&a, &cloud);
    let remaining = a.list_music_sources().unwrap();
    assert_eq!(remaining.len(), 1);
    assert!(remaining[0].enabled);
    assert_eq!(remaining[0].id, one.id);
    assert_eq!(a.get_app_settings().unwrap().locale, "en-US");
    assert_eq!(b.get_app_settings().unwrap().locale, "ko-KR");
    assert!(!b.get_app_settings().unwrap().sync_settings);
    assert!(b.sync_archive().unwrap().library.settings.is_empty());
    let fresh = device().with_platform(Platform::Mobile);
    accept_merge(&fresh, &cloud);
    assert!(fresh.get_app_settings().unwrap().sync_settings);
    assert_eq!(fresh.get_app_settings().unwrap().locale, "en-US");
    change_settings(&b, Some(true), None);
    let Outcome::Review { conflicts, .. } = run(&b, &cloud, None).unwrap() else {
        panic!("conflicting locale")
    };
    assert_eq!(conflicts[0].label, "界面语言");
}

#[test]
fn enabling_automatic_updates_on_known_scripts_requires_review_and_syncs_independently() {
    let cloud = Cloud::default();
    let pc = device().with_platform(Platform::Desktop);
    let phone = device().with_platform(Platform::Mobile);
    change_settings(&phone, Some(false), None);
    let source = pc.import_test_url_source();
    sync(&pc, &cloud);
    accept_merge(&phone, &cloud);
    let previous = phone.list_music_sources().unwrap().remove(0);
    assert!(!previous.auto_update);
    pc.set_music_source_options(SetMusicSourceOptionsRequest {
        id: source.id,
        allowed_platforms: vec!["wy".into()],
        auto_update: true,
    })
    .unwrap();
    sync(&pc, &cloud);
    let Outcome::Review { scripts, .. } = run(&phone, &cloud, None).unwrap() else {
        panic!("an update URL needs review even if the script is known")
    };
    assert!(scripts[0].contains("https://example.org/script.js"));
    assert!(phone.refresh_target(previous.id, true).is_err());
    accept_merge(&phone, &cloud);
    let current = phone.refresh_target(previous.id, true).unwrap();
    assert_eq!(current.allowed_platforms, ["wy"]);
    assert_eq!(current.source_url, source.source_url);
    assert!(!phone.get_app_settings().unwrap().sync_settings);
    sync(&phone, &cloud);
    sync(&pc, &cloud);
    let mut legacy =
        serde_json::to_value(&pc.sync_archive().unwrap().library.music_sources[0]).unwrap();
    let fields = legacy.as_object_mut().unwrap();
    fields.remove("autoUpdate");
    fields.remove("allowedPlatforms");
    let old: SourceScript = serde_json::from_value(legacy).unwrap();
    assert!(!old.auto_update);
    assert_eq!(
        old.allowed_platforms,
        crate::storage::all_source_platforms()
    );
}

#[test]
fn simultaneous_script_updates_keep_one_source_and_review_divergent_versions() {
    let cloud = Cloud::default();
    let phone = device().with_platform(Platform::Mobile);
    let pc = device().with_platform(Platform::Desktop);
    let first = phone.import_test_script("initial");
    sync(&phone, &cloud);
    accept_merge(&pc, &cloud);
    let copy = pc.list_music_sources().unwrap().remove(0);
    phone.update_test_script(first, "2.0");
    pc.update_test_script(copy, "2.0");
    sync(&phone, &cloud);
    sync(&pc, &cloud);
    sync(&phone, &cloud);
    assert_eq!(pc.list_music_sources().unwrap().len(), 1);
    let previous = phone.list_music_sources().unwrap().remove(0);
    let copy = pc.list_music_sources().unwrap().remove(0);
    phone.update_test_script(previous, "3.0");
    pc.update_test_script(copy, "4.0");
    sync(&phone, &cloud);
    let Outcome::Review {
        token, conflicts, ..
    } = run(&pc, &cloud, None).unwrap()
    else {
        panic!("expected a conflict between the versions")
    };
    assert_eq!(conflicts.len(), 1);
    let decision = Decision {
        token,
        mode: Mode::Merge,
        answers: vec![Side::Local],
    };
    run(&pc, &cloud, Some(decision)).unwrap();
    accept_merge(&phone, &cloud);
    let sources = phone.list_music_sources().unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].version, "4.0");

    let updated = phone.sync_archive().unwrap().library;
    let mut fresh = updated.clone();
    fresh.music_sources[0].initial_digest = None;
    let merged = merge::Merge::default().library(&Library::empty(), &fresh, &updated);
    assert_eq!(merged.music_sources, updated.music_sources);
}

#[test]
fn fork_merge_keeps_both_platforms_even_when_merging_from_an_opted_out_device() {
    let (pc, phone, cloud) = (
        device().with_platform(Platform::Desktop),
        device().with_platform(Platform::Mobile),
        Cloud::default(),
    );
    change_settings(&pc, None, Some("en-US"));
    sync(&pc, &cloud);
    change_settings(&phone, None, Some("zh-CN"));
    sync(&phone, &cloud);
    sync(&pc, &cloud);
    let parallel = Cloud(Mutex::new(cloud.0.lock().unwrap().clone()));
    change_settings(&pc, None, Some("ko-KR"));
    change_settings(&phone, None, Some("ja-JP"));
    sync(&pc, &cloud);
    sync(&phone, &parallel);
    cloud
        .0
        .lock()
        .unwrap()
        .0
        .extend(parallel.0.into_inner().unwrap().0);
    change_settings(&pc, Some(false), Some("zh-TW"));
    accept_merge(&pc, &cloud);
    let pc2 = device().with_platform(Platform::Desktop);
    let phone2 = device().with_platform(Platform::Mobile);
    sync(&pc2, &cloud);
    sync(&phone2, &cloud);
    assert_eq!(pc2.get_app_settings().unwrap().locale, "ko-KR");
    assert_eq!(phone2.get_app_settings().unwrap().locale, "ja-JP");
    assert_eq!(pc.get_app_settings().unwrap().locale, "zh-TW");
}

#[test]
fn restoring_old_cloud_playlists_keeps_newer_profiles_and_scripts_on_each_side() {
    let cloud = Cloud::default();
    let old_id = "1".repeat(32);
    let old = serde_json::json!({
        "schemaVersion": 1, "playlists": Library::empty().playlists, "favorites": {}
    });
    let data = encode(&old).unwrap();
    let commit = serde_json::to_vec(&serde_json::json!({
        "id": old_id, "parents": [], "device": "old", "createdAt": 1,
        "summary": { "liked": 0, "playlists": 0, "tracks": 0, "favorites": 0 },
        "digest": hash(&data),
    }))
    .unwrap();
    {
        let mut files = cloud.0.lock().unwrap();
        files
            .0
            .insert(format!("{}{old_id}.smc", remote::PREFIX), data);
        files.0.insert(
            format!("{}{old_id}-{}.commit", remote::PREFIX, hash(&commit)),
            commit,
        );
    }
    let (a, b) = (device(), device());
    change_settings(&a, None, Some("zh-CN"));
    a.import_test_script("cloud");
    toggle(&a, "song");
    sync(&a, &cloud);
    change_settings(&b, None, Some("ja-JP"));
    b.import_test_script("local");
    let before = b.sync_archive().unwrap();
    let restore = |decision| {
        tauri::async_runtime::block_on(engine::run(
            &b,
            &source(&b, "id").unwrap(),
            &cloud,
            Run {
                id: "id".into(),
                automatic: false,
                history: false,
                restore: Some(old_id.clone()),
                decision,
            },
        ))
        .unwrap()
    };
    let Outcome::Review { token, .. } = restore(None) else {
        panic!("expected review");
    };
    restore(Some(Decision {
        token,
        mode: Mode::Remote,
        answers: vec![],
    }));
    assert_eq!(before, b.sync_archive().unwrap());
    let fresh = device();
    accept_merge(&fresh, &cloud);
    assert!(fresh.user_library().unwrap().liked_tracks.is_empty());
    assert_eq!(fresh.get_app_settings().unwrap().locale, "zh-CN");
    assert_eq!(
        fresh.sync_archive().unwrap().scripts,
        a.sync_archive().unwrap().scripts
    );
}

#[test]
fn v1_restore_preserves_sources_and_preferences_and_respects_opt_out() {
    let db = device();
    let old = serde_json::json!({"schemaVersion":1,"playlists":Library::empty().playlists,"favorites":{}});
    let legacy: Library = decode(&encode(&old).unwrap()).unwrap();
    legacy.validate().unwrap();
    let mut backup = db.sync_archive().unwrap();
    backup.library = legacy;
    let script = db.import_test_script("original");
    change_settings(&db, None, Some("ko-KR"));
    let current = db.sync_archive().unwrap();
    db.commit_sync(&current, &backup, "id", "v1").unwrap();
    assert_eq!(db.sync_archive().unwrap(), current);
    let id = db.sync_backups().unwrap()[0].id;
    change_settings(&db, Some(false), Some("zh-TW"));
    db.delete_music_source(script.id).unwrap();
    db.restore_backup(id).unwrap();
    assert_eq!(db.list_music_sources().unwrap().len(), 1);
    let settings = db.get_app_settings().unwrap();
    assert!(!settings.sync_settings);
    assert_eq!(settings.locale, "zh-TW");
}

#[test]
fn cross_platform_script_transfer_deduplicates_and_preserves_new_first_position() {
    let a = device().with_platform(Platform::Desktop);
    let b = device().with_platform(Platform::Mobile);
    let cloud = Cloud::default();
    let one = a.import_test_script("one");
    sync(&a, &cloud);
    accept_merge(&b, &cloud);
    let two = a.import_test_script("two");
    a.reorder_music_sources(vec![two.id, one.id]).unwrap();
    sync(&a, &cloud);
    accept_merge(&b, &cloud);
    assert_eq!(
        b.list_music_sources().unwrap()[0].file_name.as_deref(),
        Some("two.js")
    );
    assert_eq!(
        cloud
            .0
            .lock()
            .unwrap()
            .0
            .keys()
            .filter(|key| key.ends_with(".script"))
            .count(),
        2
    );
    assert_eq!(
        b.sync_archive().unwrap().scripts,
        a.sync_archive().unwrap().scripts
    );
}

#[test]
fn reenable_settings_after_paused_sync_pulls_even_when_head_is_unchanged() {
    let (a, b, cloud) = (device(), device(), Cloud::default());
    change_settings(&a, None, Some("zh-TW"));
    sync(&a, &cloud);
    sync(&b, &cloud);
    change_settings(&b, Some(false), None);
    change_settings(&a, None, Some("en-US"));
    sync(&a, &cloud);
    sync(&b, &cloud);
    change_settings(&b, Some(true), None);
    let outcome = tauri::async_runtime::block_on(engine::run(
        &b,
        &source(&b, "id").unwrap(),
        &cloud,
        Run {
            id: "id".into(),
            automatic: true,
            history: false,
            restore: None,
            decision: None,
        },
    ))
    .unwrap();
    assert!(matches!(
        outcome,
        Outcome::Done {
            settings_changed: true,
            ..
        }
    ));
    assert_eq!(b.get_app_settings().unwrap().locale, "en-US");
}

#[test]
fn corrupt_scripts_and_concurrent_opt_out_do_not_partially_apply() {
    let (a, b, cloud) = (device(), device(), Cloud::default());
    toggle(&a, "one");
    let source = a.import_test_script("first");
    a.set_music_source_enabled(source.id, false).unwrap();
    sync(&a, &cloud);
    let initial = b.sync_archive().unwrap();
    for (name, data) in &mut cloud.0.lock().unwrap().0 {
        if name.ends_with(".script") {
            data.push(0);
        }
    }
    assert!(run(&b, &cloud, None).is_err());
    assert_eq!(b.sync_archive().unwrap(), initial);
    change_settings(&b, Some(false), None);
    assert!(
        b.commit_sync(&initial, &a.sync_archive().unwrap(), "id", "stale")
            .is_err()
    );
    assert!(b.sync_backups().unwrap().is_empty());
}

#[test]
fn automatic_checks_skip_unchanged_snapshots_and_detect_edits_on_either_side() {
    let (pc, phone, cloud) = (device(), device(), Cloud::default());
    let check = |db: &Database| {
        tauri::async_runtime::block_on(engine::run(
            db,
            &source(db, "id").unwrap(),
            &cloud,
            Run {
                id: "id".into(),
                automatic: true,
                history: false,
                restore: None,
                decision: None,
            },
        ))
    };
    assert!(matches!(check(&pc), Ok(Outcome::Done { .. })));
    assert!(matches!(check(&pc), Ok(Outcome::Unchanged)));
    toggle(&pc, "desktop");
    assert!(matches!(check(&pc), Ok(Outcome::Done { .. })));
    assert!(matches!(
        check(&phone),
        Ok(Outcome::Done { changed: true, .. })
    ));
    toggle(&phone, "mobile");
    check(&phone).unwrap();
    assert!(matches!(
        check(&pc),
        Ok(Outcome::Done { changed: true, .. })
    ));
    assert_eq!(pc.user_library().unwrap().liked_tracks.len(), 2);
    assert!(matches!(check(&pc), Ok(Outcome::Unchanged)));
    pc.set_automatic("id", false).unwrap();
    assert!(check(&pc).is_err());
}

#[test]
fn renewing_legacy_credentials_keeps_the_saved_sync_base() {
    let db = device();
    let dir = tempfile::tempdir().unwrap();
    let state = SyncManager::new(dir.path().join("sync-device.key"));
    let library = db.sync_archive().unwrap();
    db.commit_sync(&library, &library, "id", "original")
        .unwrap();
    db.renew_sync_source("id", &[1; 64], false).unwrap();
    assert!(!status(&db, &state).unwrap().sources[0].connected);
    let auth = Credentials {
        secret: "example".into(),
    };
    let data = vault::seal(&state.key_path, "id", &config(), &auth).unwrap();
    db.renew_sync_source("id", &data, false).unwrap();
    let source = &status(&db, &state).unwrap().sources[0];
    assert!(source.connected && source.automatic);
    assert_eq!(db.sync_base("id").unwrap().unwrap().0, "original");
}

#[test]
fn offline_likes_and_removal_merge_without_reverting_or_reuploading() {
    let (pc, phone, cloud) = (device(), device(), Cloud::default());
    toggle(&pc, "original");
    sync(&pc, &cloud);
    sync(&phone, &cloud);
    toggle(&pc, "original");
    toggle(&pc, "desktop");
    toggle(&phone, "mobile");
    sync(&pc, &cloud);
    sync(&phone, &cloud);
    let count = cloud.0.lock().unwrap().0.len();
    sync(&pc, &cloud);
    sync(&pc, &cloud);
    assert_eq!(count, cloud.0.lock().unwrap().0.len());
    let tracks = pc.user_library().unwrap().liked_tracks;
    assert_eq!(tracks.len(), 2);
    assert!(tracks.iter().all(|song| song.track_id != "original"));
    assert_eq!(pc.sync_archive().unwrap(), phone.sync_archive().unwrap());
    let backup = pc.sync_backups().unwrap().remove(0);
    pc.restore_backup(backup.id).unwrap();
    assert_eq!(pc.user_library().unwrap().liked_tracks.len(), 1);
}

#[test]
fn first_sync_and_emptying_likes_require_an_explicit_choice() {
    let (pc, phone, cloud) = (device(), device(), Cloud::default());
    toggle(&pc, "desktop");
    toggle(&phone, "mobile");
    sync(&pc, &cloud);
    let choose = |mode| {
        let Outcome::Review { token, .. } = run(&phone, &cloud, None).unwrap() else {
            panic!("confirmation required");
        };
        run(
            &phone,
            &cloud,
            Some(Decision {
                mode,
                token,
                answers: vec![],
            }),
        )
        .unwrap();
    };
    choose(Mode::Local);
    sync(&pc, &cloud);
    assert_eq!(
        pc.user_library().unwrap().liked_tracks[0].track_id,
        "mobile"
    );
    toggle(&phone, "mobile");
    choose(Mode::Remote);
    assert_eq!(pc.sync_archive().unwrap(), phone.sync_archive().unwrap());
}

#[test]
fn concurrent_titles_require_choice_and_stale_confirmation_is_rejected() {
    let (pc, phone, cloud) = (device(), device(), Cloud::default());
    pc.create_user_playlist(CreateUserPlaylistRequest {
        title: "start".into(),
        description: String::new(),
    })
    .unwrap();
    sync(&pc, &cloud);
    sync(&phone, &cloud);
    for (db, title) in [(&pc, "local"), (&phone, "remote")] {
        let id = db.user_library().unwrap().playlists[0].id;
        db.update_user_playlist(UpdateUserPlaylistRequest {
            id,
            title: title.into(),
            description: String::new(),
        })
        .unwrap();
    }
    sync(&phone, &cloud);
    let review = || {
        let Outcome::Review {
            token, conflicts, ..
        } = run(&pc, &cloud, None).unwrap()
        else {
            panic!("missing conflict");
        };
        assert_eq!(conflicts.len(), 1);
        Decision {
            mode: Mode::Merge,
            token,
            answers: vec![Side::Remote],
        }
    };
    let stale = review();
    toggle(&pc, "new");
    assert!(run(&pc, &cloud, Some(stale)).is_err());
    run(&pc, &cloud, Some(review())).unwrap();
    let library = pc.user_library().unwrap();
    assert_eq!(library.playlists[0].title, "remote");
    assert_eq!(library.liked_tracks.len(), 1);
}

#[test]
fn incomplete_upload_is_ignored_corruption_and_cloud_reset_preserve_local() {
    let (db, cloud) = (device(), Cloud::default());
    toggle(&db, "music");
    sync(&db, &cloud);
    let before = db.sync_archive().unwrap();
    cloud
        .0
        .lock()
        .unwrap()
        .0
        .insert("strmusic-v1-partial.smc".into(), vec![1]);
    sync(&db, &cloud);
    for (name, data) in &mut cloud.0.lock().unwrap().0 {
        if name.ends_with(".smc") {
            data.clear();
        }
    }
    assert!(run(&db, &cloud, None).is_err());
    cloud.0.lock().unwrap().0.clear();
    assert!(run(&db, &cloud, None).is_err());
    assert_eq!(db.sync_archive().unwrap(), before);
}

#[test]
fn restore_validates_asset_and_rolls_back_failed_apply() {
    let db = device();
    let initial = db.sync_archive().unwrap();
    let mut broken = initial.clone();
    broken.library.playlists.get_mut("liked").unwrap().cover = Cover::Custom("0".repeat(64));
    assert!(db.commit_sync(&initial, &broken, "id", "rev").is_err());
    assert_eq!(db.sync_archive().unwrap(), initial);
    assert!(db.sync_backups().unwrap().is_empty());
    toggle(&db, "concurrent");
    assert!(db.commit_sync(&initial, &initial, "id", "rev").is_err());
    assert_eq!(db.user_library().unwrap().liked_tracks.len(), 1);
}

#[test]
fn separate_devices_fork_and_merge_both_revisions() {
    let (a, b, cloud) = (device(), device(), Cloud::default());
    toggle(&a, "base");
    sync(&a, &cloud);
    sync(&b, &cloud);
    let parallel = Cloud(Mutex::new(cloud.0.lock().unwrap().clone()));
    toggle(&a, "a");
    toggle(&b, "b");
    sync(&a, &cloud);
    sync(&b, &parallel);
    cloud
        .0
        .lock()
        .unwrap()
        .0
        .extend(parallel.0.into_inner().unwrap().0);
    let Outcome::Review { token, .. } = run(&a, &cloud, None).unwrap() else {
        panic!("expected branch choice")
    };
    run(
        &a,
        &cloud,
        Some(Decision {
            token,
            mode: Mode::Merge,
            answers: vec![],
        }),
    )
    .unwrap();
    sync(&b, &cloud);
    assert_eq!(b.user_library().unwrap().liked_tracks.len(), 3);
}

#[test]
fn credentials_are_bound_to_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync-device.key");
    let mut config = config();
    let auth = Credentials {
        secret: "test secret".into(),
    };
    let encrypted = vault::seal(&path, "id", &config, &auth).unwrap();
    assert_eq!(
        vault::open(&path, "id", &config, encrypted.clone())
            .unwrap()
            .secret,
        auth.secret
    );
    assert!(vault::open(&path, "another-id", &config, encrypted.clone()).is_err());
    assert!(vault::open(&path, "id", &config, vec![1; 64]).is_err());
    config.endpoint = "https://example.net".into();
    assert!(vault::open(&path, "id", &config, encrypted).is_err());
}

#[test]
fn covers_and_favorites_survive_transfer_and_cloud_restore() {
    use crate::storage::{
        PlaylistCoverMode, SaveFavoritePlaylistRequest, SetUserPlaylistCoverRequest,
    };
    let (pc, phone, cloud) = (device(), device(), Cloud::default());
    toggle(&phone, "old");
    toggle(&phone, "old");
    toggle(&pc, "first");
    let original = pc.user_library().unwrap();
    pc.set_user_playlist_cover(SetUserPlaylistCoverRequest {
        id: original.liked_playlist.id,
        cover_mode: PlaylistCoverMode::Track,
        cover_track_id: Some(original.liked_tracks[0].id),
        custom_cover_data: None,
    })
    .unwrap();
    pc.save_favorite(SaveFavoritePlaylistRequest {
        provider_id: "tx".into(),
        remote_id: "123".into(),
        title: "收藏".into(),
        author: String::new(),
        description: String::new(),
        song_count: 5,
        cover: None,
    })
    .unwrap();
    let png = "data:image/png;base64,iVBORw0KGgo=";
    for _ in 0..2 {
        let custom = pc
            .create_user_playlist(CreateUserPlaylistRequest {
                title: "旅行".into(),
                description: String::new(),
            })
            .unwrap();
        pc.set_user_playlist_cover(SetUserPlaylistCoverRequest {
            id: custom.id,
            cover_mode: PlaylistCoverMode::Custom,
            cover_track_id: None,
            custom_cover_data: Some(png.into()),
        })
        .unwrap();
    }
    sync(&pc, &cloud);
    let old = pc.sync_base("id").unwrap().unwrap().0;
    sync(&phone, &cloud);
    let copied = phone.user_library().unwrap();
    assert_eq!(copied.playlists.len(), 2);
    assert_eq!(
        copied.liked_playlist.cover_track_id,
        Some(copied.liked_tracks[0].id)
    );
    assert_ne!(copied.liked_tracks[0].id, original.liked_tracks[0].id);
    assert_eq!(phone.list_favorites().unwrap().len(), 1);
    assert_eq!(copied.playlists[0].custom_cover_data.as_deref(), Some(png));
    assert_eq!(
        cloud
            .0
            .lock()
            .unwrap()
            .0
            .keys()
            .filter(|k| k.ends_with(".cover"))
            .count(),
        1
    );
    toggle(&phone, "second");
    sync(&phone, &cloud);
    let latest = phone.sync_base("id").unwrap().unwrap().0;
    for (key, bytes) in &mut cloud.0.lock().unwrap().0 {
        if key.contains(&latest) && key.ends_with(".commit") {
            bytes.clear();
        }
    }
    assert!(run(&phone, &cloud, None).is_err());
    let history = tauri::async_runtime::block_on(engine::run(
        &phone,
        &source(&phone, "id").unwrap(),
        &cloud,
        Run {
            id: "id".into(),
            automatic: false,
            history: true,
            restore: None,
            decision: None,
        },
    ))
    .unwrap();
    let Outcome::History { revisions, skipped } = history else {
        panic!("history required")
    };
    assert_eq!(skipped, 1);
    assert_eq!(revisions[0].id, old);
    let restore = |decision| {
        tauri::async_runtime::block_on(engine::run(
            &phone,
            &source(&phone, "id").unwrap(),
            &cloud,
            Run {
                id: "id".into(),
                automatic: false,
                history: false,
                restore: Some(old.clone()),
                decision,
            },
        ))
        .unwrap()
    };
    let Outcome::Review { token, .. } = restore(None) else {
        panic!("restore must be confirmed")
    };
    restore(Some(Decision {
        mode: Mode::Remote,
        token,
        answers: vec![],
    }));
    assert_ne!(phone.sync_base("id").unwrap().unwrap().0, old);
    assert_eq!(phone.sync_archive().unwrap(), pc.sync_archive().unwrap());
}

#[test]
fn upgrade_v1_preserves_existing_rows_and_identity_on_reopen() {
    let path = std::env::temp_dir().join(format!("strmusic-sync-{}.db", Uuid::new_v4()));
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../storage/migrations/0001_initial.sql"))
        .unwrap();
    old.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);
        INSERT INTO schema_migrations VALUES(1,1);
        INSERT INTO user_playlists(kind,title,created_at,updated_at) VALUES('custom','已有歌单',1,1);
        INSERT INTO user_playlist_tracks(playlist_id,provider_id,track_id,title,added_at) VALUES(1,'kg','123','旧曲目',1);").unwrap();
    drop(old);
    let upgraded = Database::open(&path).unwrap().sync_archive().unwrap();
    assert_eq!(upgraded.library.summary().tracks, 1);
    assert_eq!(
        Database::open(&path).unwrap().sync_archive().unwrap(),
        upgraded
    );
    std::fs::remove_file(path).unwrap();
}
