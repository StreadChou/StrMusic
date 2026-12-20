use super::*;
use crate::{
    storage::music_source::{clean_file_name, parse_metadata, prepare_update, validate_remote_url},
    sync::model::{Archive, CORRUPT, MAX_ASSETS, SourceScript, hash, is_hex},
};
use std::collections::BTreeMap;

fn corrupt() -> StorageError {
    StorageError::InvalidInput(CORRUPT.into())
}

impl SourceScript {
    pub fn validate(&self) -> Result<(), StorageError> {
        let meta = prepare_update(
            &self.name,
            &self.description,
            &self.author,
            &self.version,
            &self.homepage,
        )?;
        source_update::platform_json(&self.allowed_platforms)?;
        if !is_hex(&self.digest, 64)
            || !is_hex(self.identity(), 64)
            || (self.auto_update && self.origin != MusicSourceOrigin::Url)
            || meta.name != self.name
            || meta.description != self.description
            || meta.author != self.author
            || meta.version != self.version
            || meta.homepage != self.homepage
            || self.name.chars().any(|c| c.is_control() && c != '\n')
        {
            return Err(corrupt());
        }
        match (self.origin, &self.file_name, &self.source_url) {
            (MusicSourceOrigin::File, Some(name), None) if clean_file_name(name)? == *name => {
                Ok(())
            }
            (MusicSourceOrigin::Url, None, Some(url))
                if validate_remote_url(url)?.as_str() == url =>
            {
                Ok(())
            }
            _ => Err(corrupt()),
        }
    }

    pub fn validate_script(&self, script: &str) -> Result<(), StorageError> {
        if hash(script.as_bytes()) != self.digest {
            return Err(corrupt());
        }
        parse_metadata(script, &self.name)?;
        Ok(())
    }
}

pub(super) fn export(connection: &Connection, archive: &mut Archive) -> Result<(), StorageError> {
    let mut total = 0;
    let mut statement = connection.prepare(&format!(
        "SELECT {MUSIC_SOURCE_COLUMNS}, script, initial_digest FROM music_sources ORDER BY sort_order, id"
    ))?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let item = music_source_from_row(row)?;
        let script: String = row.get("script")?;
        total += script.len();
        if total > MAX_ASSETS {
            return Err(StorageError::InvalidInput(
                "音乐源脚本合计超过 64 MiB".into(),
            ));
        }
        let digest = hash(script.as_bytes());
        archive.scripts.insert(digest.clone(), script);
        archive.library.music_sources.push(SourceScript {
            digest,
            initial_digest: row.get("initial_digest")?,
            name: item.name,
            description: item.description,
            author: item.author,
            version: item.version,
            homepage: item.homepage,
            origin: item.origin,
            source_url: item.source_url,
            file_name: item.file_name,
            enabled: item.enabled,
            allowed_platforms: item.allowed_platforms,
            auto_update: item.auto_update,
            created_at: item.created_at,
            updated_at: item.updated_at,
        });
    }
    Ok(())
}

pub(super) fn apply(
    tx: &Transaction<'_>,
    before: &Archive,
    after: &Archive,
) -> Result<(), StorageError> {
    // 只为内容相同的脚本保留运行时编号，避免新版脚本命中旧的 QuickJS 实例。
    let mut ids: BTreeMap<_, _> = before
        .library
        .music_sources
        .iter()
        .map(|s| &s.digest)
        .zip(list_music_source_ids(tx)?)
        .collect();
    for (order, item) in after.library.music_sources.iter().enumerate() {
        let script = after.scripts.get(&item.digest).ok_or_else(corrupt)?;
        item.validate_script(script)?;
        let id = ids.remove(&item.digest);
        tx.execute(
            "INSERT INTO music_sources (id, name, description, author, version, homepage, origin,
                source_url, file_name, script, script_bytes, enabled, sort_order, created_at, updated_at,
                allowed_platforms, auto_update, initial_digest)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, description=excluded.description,
                author=excluded.author, version=excluded.version, homepage=excluded.homepage,
                origin=excluded.origin, source_url=excluded.source_url, file_name=excluded.file_name,
                enabled=excluded.enabled, sort_order=excluded.sort_order,
                allowed_platforms=excluded.allowed_platforms, auto_update=excluded.auto_update,
                initial_digest=excluded.initial_digest,
                created_at=excluded.created_at, updated_at=excluded.updated_at",
            params![id, item.name, item.description, item.author, item.version, item.homepage,
                item.origin.as_str(), item.source_url, item.file_name, script, script.len(), item.enabled,
                order, item.created_at, item.updated_at, source_update::platform_json(&item.allowed_platforms)?,
                item.auto_update, item.initial_digest],
        )?;
    }
    for id in ids.into_values() {
        tx.execute("DELETE FROM music_sources WHERE id=?1", [id])?;
    }
    Ok(())
}
