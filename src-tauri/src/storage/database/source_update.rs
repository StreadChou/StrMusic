use super::*;
use crate::{storage::music_source::parse_metadata, sync::model::hash};
use semver::Version;

fn invalid(message: &str) -> StorageError {
    StorageError::InvalidInput(message.into())
}

pub(super) fn platform_json(platforms: &[String]) -> Result<String, StorageError> {
    let ordered: Vec<_> = SOURCE_PLATFORMS
        .into_iter()
        .filter(|id| platforms.iter().any(|platform| platform == id))
        .collect();
    if ordered.is_empty() || ordered.len() != platforms.len() {
        return Err(invalid("请至少选择一个有效平台，平台不能重复"));
    }
    serde_json::to_string(&ordered).map_err(|_| invalid("音乐源平台配置无效"))
}

fn version(value: &str) -> Option<Version> {
    let value = value.trim().trim_start_matches(['v', 'V']);
    Version::parse(value).ok().or_else(|| {
        let mut parts = value.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        parts
            .next()
            .is_none()
            .then(|| Version::new(major, minor, patch))
    })
}

fn check_script(script: &str) -> Result<(), StorageError> {
    let body = script.split_once("*/").map_or("", |(_, body)| body.trim());
    if body.is_empty() || body.starts_with('<') || script.contains('\0') {
        return Err(invalid("更新文件缺少有效的脚本内容"));
    }
    // Compile in a disposable runtime, without invoking the resulting function or installing lx.
    let failure = |_| invalid("新脚本未通过语法检查，已保留原音乐源");
    let runtime = rquickjs::Runtime::new().map_err(failure)?;
    runtime.set_memory_limit(128 * 1024 * 1024);
    runtime.set_max_stack_size(512 * 1024);
    let start = std::time::Instant::now();
    runtime.set_interrupt_handler(Some(Box::new(move || start.elapsed().as_secs() >= 5)));
    let context = rquickjs::Context::full(&runtime).map_err(failure)?;
    context.with(|ctx| {
        let compile: rquickjs::Function = ctx.globals().get("Function").map_err(failure)?;
        let _: rquickjs::Function = compile.call((script,)).map_err(failure)?;
        Ok(())
    })
}

impl Database {
    pub fn set_music_source_options(
        &self,
        request: SetMusicSourceOptionsRequest,
    ) -> Result<MusicSource, StorageError> {
        let platforms = platform_json(&request.allowed_platforms)?;
        let connection = self.connection()?;
        let item = music_source_by_id(&connection, request.id)?;
        if request.auto_update && item.origin != MusicSourceOrigin::Url {
            return Err(invalid("仅链接导入的音乐源支持自动更新"));
        }
        connection.execute(
            "UPDATE music_sources SET allowed_platforms=?1, auto_update=?2, updated_at=max(updated_at+1, ?3)
             WHERE id=?4 AND (allowed_platforms<>?1 OR auto_update<>?2)",
            params![platforms, request.auto_update, unix_now(), request.id],
        )?;
        music_source_by_id(&connection, request.id)
    }

    pub(crate) fn refresh_target(
        &self,
        id: i64,
        automatic: bool,
    ) -> Result<MusicSource, StorageError> {
        let connection = self.connection()?;
        let item = music_source_by_id(&connection, id)?;
        if automatic && !item.auto_update {
            return Err(invalid("该音乐源已关闭自动更新"));
        }
        Ok(item)
    }

    pub(in crate::storage) fn apply_source_refresh(
        &self,
        target: MusicSource,
        mut incoming: PreparedMusicSource,
        automatic: bool,
    ) -> Result<MusicSourceRefresh, StorageError> {
        let changed = || invalid("音乐源已变更，请重新检查更新");
        let id = target.id;
        if target.origin != incoming.origin || target.source_url != incoming.source_url {
            return Err(changed());
        }
        let original: String = self
            .connection()?
            .query_row(
                "SELECT script FROM music_sources WHERE id=?1 AND updated_at=?2",
                params![id, target.updated_at],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(changed)?;
        if original == incoming.script {
            return Ok(MusicSourceRefresh {
                source: target,
                updated: false,
            });
        }
        let old = parse_metadata(&original, &target.name)?;
        if let Some(current) = version(&old.version) {
            let next = version(&incoming.version)
                .ok_or_else(|| invalid("无法确认新脚本的版本，已保留当前版本"))?;
            if next.cmp_precedence(&current).is_lt() {
                return Err(invalid("新脚本版本较低，已保留当前版本"));
            }
        }
        check_script(&incoming.script)?;
        let initial = hash(original.as_bytes());
        let digest = hash(incoming.script.as_bytes());
        let connection = self.connection()?;
        let tx = connection.unchecked_transaction()?;
        let current = music_source_by_id(&tx, id)?;
        if current.updated_at != target.updated_at
            || current.source_url != target.source_url
            || automatic && !current.auto_update
        {
            return Err(changed());
        }
        let duplicate: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM music_sources WHERE id<>?1 AND (script=?2 OR initial_digest=?3))",
            params![id, incoming.script, digest], |row| row.get(0),
        )?;
        if duplicate {
            return Err(invalid("该脚本已属于其他音乐源，已保留当前版本"));
        }
        for (saved, previous, next) in [
            (current.name, old.name, &mut incoming.name),
            (
                current.description,
                old.description,
                &mut incoming.description,
            ),
            (current.author, old.author, &mut incoming.author),
            (current.homepage, old.homepage, &mut incoming.homepage),
        ] {
            if saved != previous {
                *next = saved;
            }
        }
        let count = tx.execute(
            "UPDATE music_sources SET name=?1, description=?2, author=?3, version=?4, homepage=?5,
             file_name=?6, script=?7, script_bytes=?8, updated_at=max(updated_at+1, ?9),
             initial_digest=coalesce(initial_digest, ?10) WHERE id=?11 AND script=?12",
            params![
                incoming.name,
                incoming.description,
                incoming.author,
                incoming.version,
                incoming.homepage,
                incoming.file_name,
                incoming.script,
                incoming.script_bytes(),
                unix_now(),
                initial,
                id,
                original
            ],
        )?;
        if count != 1 {
            return Err(changed());
        }
        let source = music_source_by_id(&tx, id)?;
        tx.commit()?;
        Ok(MusicSourceRefresh {
            source,
            updated: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::music_source::{prepare_local_import, prepare_update};

    fn script(v: &str) -> PreparedMusicSource {
        let js = format!(
            "/*!\n * @name Demo\n * @version {v}\n */\nconst lx = globalThis.lx; lx.send('inited', {{}});"
        );
        let mut item = prepare_local_import(js, "demo.js".into()).unwrap();
        item.origin = MusicSourceOrigin::Url;
        item.file_name = None;
        item.source_url = Some("https://example.org/demo.js".into());
        item
    }

    fn options(id: i64, automatic: bool) -> SetMusicSourceOptionsRequest {
        SetMusicSourceOptionsRequest {
            id,
            auto_update: automatic,
            allowed_platforms: vec!["kg".into()],
        }
    }

    #[test]
    fn upgrades_v2_in_place_and_checks_platform_at_selection_and_load() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(include_str!("../migrations/0001_initial.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../migrations/0002_library_sync.sql"))
            .unwrap();
        connection.execute_batch("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);
            INSERT INTO schema_migrations VALUES (2,1);
            INSERT INTO music_sources(name, origin, file_name, script, script_bytes, created_at, updated_at)
            VALUES ('old','file','old.js','/* */',5,1,1);").unwrap();
        migrate(&connection).unwrap();
        migrate(&connection).unwrap();
        let db = Database {
            connection: Mutex::new(connection),
            platform: crate::sync::model::Platform::Desktop,
        };
        let item = db.list_music_sources().unwrap().remove(0);
        assert_eq!(item.allowed_platforms, all_source_platforms());
        assert!(!item.auto_update);
        assert!(db.set_music_source_options(options(item.id, true)).is_err());
        let previous = db.list_enabled_music_source_refs("wy").unwrap().remove(0);
        for invalid in [
            vec![],
            vec!["kg".into(), "kg".into()],
            vec!["unknown".into()],
        ] {
            assert!(
                db.set_music_source_options(SetMusicSourceOptionsRequest {
                    allowed_platforms: invalid,
                    ..options(item.id, false)
                })
                .is_err()
            );
        }
        db.set_music_source_options(options(item.id, false))
            .unwrap();
        assert!(db.list_enabled_music_source_refs("wy").unwrap().is_empty());
        assert!(db.music_source_runtime_config(&previous, "wy").is_err());
        let current = db.list_enabled_music_source_refs("kg").unwrap().remove(0);
        assert!(db.music_source_runtime_config(&current, "wy").is_err());
        assert!(db.music_source_runtime_config(&current, "kg").is_ok());
    }

    #[test]
    fn refresh_preserves_custom_fields_and_uses_the_actual_version() {
        let db = Database::open(Path::new(":memory:")).unwrap();
        let first = db.insert_music_source(script("v1.9")).unwrap();
        assert!(db.refresh_target(first.id, true).is_err());
        db.update_music_source(
            first.id,
            prepare_update("昵称", "说明", "", "99.0", "").unwrap(),
        )
        .unwrap();
        db.set_music_source_enabled(first.id, false).unwrap();
        let target = db
            .set_music_source_options(options(first.id, true))
            .unwrap();
        let saved = db
            .apply_source_refresh(target.clone(), script("1.10.0"), true)
            .unwrap();
        assert!(saved.updated);
        let item = saved.source;
        assert_eq!(item.name, "昵称");
        assert_eq!(item.description, "说明");
        assert_eq!(item.version, "1.10.0");
        assert_eq!(item.id, first.id);
        assert_eq!(item.created_at, first.created_at);
        assert!(item.updated_at > target.updated_at);
        assert_eq!(item.allowed_platforms, ["kg"]);
        assert!(item.auto_update && !item.enabled);
        assert!(
            !db.apply_source_refresh(item.clone(), script("1.10.0"), true)
                .unwrap()
                .updated
        );
        assert!(
            db.apply_source_refresh(item.clone(), script("1.9"), true)
                .is_err()
        );
        assert!(
            db.apply_source_refresh(item.clone(), script(""), true)
                .is_err()
        );
        let mut broken = script("2.0");
        broken.script.push_str("(;");
        assert!(db.apply_source_refresh(item.clone(), broken, true).is_err());
        assert_eq!(
            db.list_music_sources().unwrap()[0].updated_at,
            item.updated_at
        );
        let mut patch = script("1.10.0");
        patch.script.push_str("\n// hotfix");
        assert!(db.apply_source_refresh(item, patch, true).unwrap().updated);
    }

    #[test]
    fn rejects_duplicate_and_stale_refreshes() {
        let db = Database::open(Path::new(":memory:")).unwrap();
        let id = db.insert_music_source(script("1")).unwrap().id;
        let target = db.set_music_source_options(options(id, true)).unwrap();
        db.insert_music_source(script("2")).unwrap();
        assert!(
            db.apply_source_refresh(target.clone(), script("2"), true)
                .is_err()
        );
        let manual = db.set_music_source_options(options(id, false)).unwrap();
        assert!(db.apply_source_refresh(target, script("3"), true).is_err());
        assert_eq!(db.list_music_sources().unwrap()[0].version, "1");
        db.delete_music_source(id).unwrap();
        assert!(db.apply_source_refresh(manual, script("3"), false).is_err());
        assert_eq!(db.list_music_sources().unwrap().len(), 1);
    }
}
