use super::{
    Source,
    merge::{Conflict, Merge, Side},
    model::*,
    remote::{Files, PREFIX, Remote},
};
use crate::storage::{Database, validate_custom_cover};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub decision: Option<Decision>,
    pub restore: Option<String>,
    #[serde(default)]
    pub history: bool,
    #[serde(default)]
    pub automatic: bool,
}
#[derive(Deserialize)]
pub struct Decision {
    pub token: String,
    pub mode: Mode,
    #[serde(default)]
    pub answers: Vec<Side>,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Local,
    Remote,
    Merge,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Revision {
    pub id: String,
    pub parents: Vec<String>,
    pub device: String,
    pub created_at: i64,
    pub summary: Summary,
    digest: String,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Outcome {
    Unchanged,
    Done {
        changed: bool,
        pending: bool,
        summary: Summary,
    },
    Review {
        token: String,
        reason: String,
        local: Summary,
        remote: Box<Revision>,
        conflicts: Vec<Conflict>,
        mergeable: bool,
    },
    History {
        revisions: Vec<Revision>,
        skipped: usize,
    },
}

struct Entry {
    parents: Vec<String>,
    digest: String,
    key: String,
}
struct Catalog {
    entries: BTreeMap<String, Entry>,
    heads: Vec<String>,
}

impl Catalog {
    fn from_files(files: &Files) -> Result<Self> {
        let mut entries = BTreeMap::new();
        let mut parents = BTreeSet::new();
        for (name, key) in files {
            let Some(stem) = name
                .strip_prefix(PREFIX)
                .and_then(|s| s.strip_suffix(".commit"))
            else {
                continue;
            };
            let parts: Vec<_> = stem.split('-').collect();
            if !(2..=4).contains(&parts.len()) {
                return Err(CORRUPT.into());
            }
            let (digest, ids) = parts.split_last().ok_or(CORRUPT)?;
            if !is_hex(digest, 64) || !ids.iter().all(|id| is_hex(id, 32)) {
                return Err(CORRUPT.into());
            }
            let id = ids[0].to_owned();
            let links: Vec<String> = ids[1..].iter().map(|s| s.to_string()).collect();
            parents.extend(links.iter().cloned());
            if entries
                .insert(
                    id,
                    Entry {
                        parents: links,
                        digest: digest.to_string(),
                        key: key.clone(),
                    },
                )
                .is_some()
            {
                return Err(CORRUPT.into());
            }
        }
        let heads = entries
            .keys()
            .filter(|k| !parents.contains(*k))
            .cloned()
            .collect::<Vec<_>>();
        if !parents.iter().all(|p| entries.contains_key(p)) || heads.len() > 64 {
            return Err("云端版本链不完整，请稍后重试或恢复历史存档".into());
        }
        // 从所有分支末端向前剥离已处理的版本，拒绝含循环的目录。
        let mut children = BTreeMap::new();
        for entry in entries.values() {
            for parent in &entry.parents {
                *children.entry(parent).or_insert(0usize) += 1;
            }
        }
        let mut queue: Vec<_> = heads.iter().collect();
        let mut count = 0;
        while let Some(id) = queue.pop() {
            count += 1;
            for parent in &entries[id].parents {
                let remaining = children.get_mut(parent).ok_or(CORRUPT)?;
                *remaining -= 1;
                if *remaining == 0 {
                    queue.push(parent);
                }
            }
        }
        if count != entries.len() {
            return Err(CORRUPT.into());
        }
        Ok(Self { entries, heads })
    }

    fn ancestors(&self, id: &str) -> BTreeSet<String> {
        let mut todo = vec![id.to_owned()];
        let mut visited = BTreeSet::new();
        while let Some(item) = todo.pop() {
            if visited.insert(item.clone())
                && let Some(entry) = self.entries.get(&item)
            {
                todo.extend(entry.parents.iter().cloned());
            }
        }
        visited
    }

    async fn revision(&self, remote: &dyn Remote, id: &str) -> Result<Revision> {
        let entry = self.entries.get(id).ok_or(CORRUPT)?;
        let bytes = remote.read(&entry.key, 16 * 1024).await?;
        if hash(&bytes) != entry.digest {
            return Err(CORRUPT.into());
        }
        let revision: Revision = serde_json::from_slice(&bytes).map_err(|_| CORRUPT)?;
        if revision.id != id
            || revision.parents != entry.parents
            || !is_hex(&revision.digest, 64)
            || revision.device.len() > 180
        {
            return Err(CORRUPT.into());
        }
        Ok(revision)
    }
}

async fn fetch(remote: &dyn Remote, files: &Files, revision: &Revision) -> Result<Library> {
    let name = format!("{PREFIX}{}.smc", revision.id);
    let key = files
        .get(&name)
        .ok_or("找不到云端存档，请稍后重试或恢复历史版本")?;
    let bytes = remote.read(key, MAX_ARCHIVE).await?;
    if hash(&bytes) != revision.digest {
        return Err(CORRUPT.into());
    }
    let library: Library = decode(&bytes)?;
    library.validate().map_err(|e| e.to_string())?;
    if library.summary() != revision.summary {
        return Err(CORRUPT.into());
    }
    Ok(library)
}

async fn publish(remote: &dyn Remote, name: &str, bytes: Vec<u8>) -> Result<Files> {
    let len = bytes.len();
    let digest = hash(&bytes);
    remote.write(name, bytes).await?;
    let files = remote.list().await?;
    let key = files.get(name).ok_or("同步源正处理上传，请稍后重新同步")?;
    if hash(&remote.read(key, len).await?) != digest {
        return Err("同步源写入校验失败，已停止同步".into());
    }
    Ok(files)
}

async fn sync_assets(
    remote: &dyn Remote,
    files: &Files,
    local: &Archive,
    target: Library,
) -> Result<Archive> {
    let mut assets = BTreeMap::new();
    let mut total = 0;
    for digest in target.assets().collect::<BTreeSet<_>>() {
        let name = format!("{PREFIX}{digest}.cover");
        let data = if let Some(value) = local.assets.get(digest) {
            if !files.contains_key(&name) {
                publish(remote, &name, value.as_bytes().to_vec()).await?;
            }
            value.clone()
        } else {
            let key = files.get(&name).ok_or("云端缺少封面，请检查历史版本")?;
            let raw = remote.read(key, 6 * 1024 * 1024).await?;
            if hash(&raw) != *digest {
                return Err(CORRUPT.into());
            }
            let value = std::str::from_utf8(&raw).map_err(|_| CORRUPT)?;
            validate_custom_cover(value).map_err(|e| e.to_string())?
        };
        total += data.len();
        if total > MAX_ASSETS {
            return Err("封面总量超出限制".into());
        }
        assets.insert(digest.clone(), data);
    }
    Ok(Archive {
        library: target,
        assets,
    })
}

fn decide(
    run: &Run,
    base: Option<&Library>,
    local: &Library,
    cloud: &Library,
    force_review: bool,
) -> (Library, Vec<Conflict>, Option<&'static str>) {
    let empty = Library::empty();
    let answers = run
        .decision
        .as_ref()
        .map_or(&[][..], |d| d.answers.as_slice());
    let mut merge = Merge {
        answers,
        ..Default::default()
    };
    let merged = merge.library(base.unwrap_or(&empty), local, cloud);
    let reason = if run.restore.is_some() {
        Some("恢复此版本会替换本地音乐库，并发布为新的云端版本")
    } else if force_review {
        Some("本机与云端的版本已分叉，请选择同步方式")
    } else if base.is_none() && local != &empty && cloud != &empty && local != cloud {
        Some("首次连接时两端均有数据，请确认合并方式")
    } else if !merge.conflicts.is_empty() {
        Some("两端修改了相同内容，请处理冲突")
    } else if merged.large_deletion_from(local) || merged.large_deletion_from(cloud) {
        Some("即将清空集合或移除大量内容，请确认")
    } else {
        None
    };
    (merged, merge.conflicts, reason)
}

pub async fn run(db: &Database, source: &Source, remote: &dyn Remote, run: Run) -> Result<Outcome> {
    if run.automatic
        && (!source.automatic || run.history || run.restore.is_some() || run.decision.is_some())
    {
        return Err("自动同步设置已变化，请刷新同步源".into());
    }
    let files = remote.list().await?;
    let catalog = Catalog::from_files(&files)?;
    if run.history {
        let mut revisions = Vec::new();
        let mut pending = catalog.heads.clone();
        let mut seen = BTreeSet::new();
        let mut skipped = 0;
        while !pending.is_empty() && revisions.len() < 10 && seen.len() < 64 {
            let id = pending.remove(0);
            if !seen.insert(id.clone()) {
                continue;
            }
            // 版本文件名包含父版本 ID，记录内容损坏时仍可追溯历史。
            pending.extend(catalog.entries[&id].parents.iter().cloned());
            match catalog.revision(remote, &id).await {
                Ok(revision) => revisions.push(revision),
                Err(error) if error == CORRUPT => skipped += 1,
                Err(error) => return Err(error),
            }
        }
        return Ok(Outcome::History { revisions, skipped });
    }
    let before = db.sync_archive().map_err(|e| e.to_string())?;
    before.library.validate().map_err(|e| e.to_string())?;
    let local = &before.library;
    let saved = db.sync_base(&source.id).map_err(|e| e.to_string())?;
    let base_id = saved.as_ref().map(|(id, _)| id);
    if base_id.is_some() && catalog.heads.is_empty() {
        return Err("上次同步的版本已从云端消失，已暂停同步，请检查账号和目录".into());
    }
    // Published revisions are immutable. A manual sync still re-reads and verifies the archive.
    if run.automatic
        && let Some((id, base)) = &saved
        && catalog.heads.as_slice() == std::slice::from_ref(id)
        && local == base
        && files.contains_key(&format!("{PREFIX}{id}.smc"))
        && local
            .assets()
            .all(|key| files.contains_key(&format!("{PREFIX}{key}.cover")))
    {
        return Ok(Outcome::Unchanged);
    }
    let mut parents = catalog.heads.clone();
    let mut target = local.clone();
    let mut existing = None;
    if let Some(first) = parents.first().cloned() {
        // 一次只归并两个分支，其他未参与的版本继续作为独立分支保留。
        let mut fork = parents.len() > 1;
        let preferred = base_id
            .and_then(|id| parents.iter().find(|p| *p == id))
            .or_else(|| {
                base_id.and_then(|id| parents.iter().find(|p| catalog.ancestors(p).contains(id)))
            })
            .cloned()
            .unwrap_or(first);
        let mut selected = preferred.clone();
        let mut base = saved.as_ref().map(|(_, library)| library.clone());
        parents = vec![preferred.clone()];
        if let Some(restore) = &run.restore {
            selected = restore.clone();
        } else if catalog.heads.len() > 1 && base_id == Some(&preferred) {
            selected = catalog
                .heads
                .iter()
                .find(|id| **id != preferred)
                .ok_or(CORRUPT)?
                .clone();
            parents.push(selected.clone());
            let left = catalog.ancestors(&preferred);
            let right = catalog.ancestors(&selected);
            let common: BTreeSet<_> = left.intersection(&right).cloned().collect();
            let older: BTreeSet<_> = common
                .iter()
                .flat_map(|id| catalog.entries[id].parents.iter().cloned())
                .collect();
            let mut latest = common.difference(&older);
            base = match (latest.next(), latest.next()) {
                (Some(id), None) => {
                    Some(fetch(remote, &files, &catalog.revision(remote, id).await?).await?)
                }
                _ => None,
            };
            fork = true;
        } else if base_id.is_some_and(|id| !catalog.ancestors(&preferred).contains(id)) {
            base = None;
            fork = true;
        }
        let revision = catalog.revision(remote, &selected).await?;
        let cloud = fetch(remote, &files, &revision).await?;
        let (merged, conflicts, reason) = decide(&run, base.as_ref(), local, &cloud, fork);
        target = if let Some(reason) = reason {
            let token = hash(
                &serde_json::to_vec(&(
                    &run.id,
                    &run.restore,
                    local,
                    &catalog.heads,
                    &revision,
                    base_id,
                ))
                .map_err(|_| CORRUPT)?,
            );
            let Some(decision) = run.decision else {
                return Ok(Outcome::Review {
                    token,
                    reason: reason.into(),
                    local: local.summary(),
                    remote: Box::new(revision),
                    conflicts,
                    mergeable: run.restore.is_none(),
                });
            };
            if decision.token != token || (run.restore.is_some() && decision.mode != Mode::Remote) {
                return Err("存档已变化，请重新确认".into());
            }
            match decision.mode {
                Mode::Local => local.clone(),
                Mode::Remote => cloud.clone(),
                Mode::Merge if decision.answers.len() == conflicts.len() => merged,
                Mode::Merge => return Err("请确认全部冲突".into()),
            }
        } else {
            if run.decision.is_some() {
                return Err("存档已变化，请重新同步".into());
            }
            merged
        };
        if target == cloud && parents.len() == 1 && run.restore.is_none() {
            existing = Some(selected);
        }
    } else if run.restore.is_some() || run.decision.is_some() {
        return Err("待确认的云端存档不存在".into());
    }
    target.validate().map_err(|e| e.to_string())?;
    let after = sync_assets(remote, &files, &before, target).await?;
    let changed = before.library != after.library;
    let summary = after.library.summary();
    let revision = if let Some(id) = existing {
        id
    } else {
        let id = Uuid::new_v4().simple().to_string();
        let bytes = encode(&after.library)?;
        let metadata = Revision {
            id: id.clone(),
            device: source.config.device.clone(),
            created_at: now(),
            parents: parents.clone(),
            digest: hash(&bytes),
            summary: summary.clone(),
        };
        let latest = publish(remote, &format!("{PREFIX}{id}.smc"), bytes).await?;
        if Catalog::from_files(&latest)?.heads != catalog.heads
            || db.sync_archive().map_err(|e| e.to_string())?.library != *local
        {
            return Err("上传时音乐库已变化，请重新同步".into());
        }
        let json = serde_json::to_vec(&metadata).map_err(|_| CORRUPT)?;
        let name = format!(
            "{PREFIX}{id}-{}.commit",
            parents
                .iter()
                .cloned()
                .chain([hash(&json)])
                .collect::<Vec<_>>()
                .join("-")
        );
        publish(remote, &name, json).await?;
        id
    };
    let latest = Catalog::from_files(&remote.list().await?)?;
    if !latest.heads.contains(&revision) {
        return Err("云端出现新版本，请重新同步".into());
    }
    db.commit_sync(&before, &after, &source.id, &revision)
        .map_err(|e| e.to_string())?;
    Ok(Outcome::Done {
        changed,
        pending: latest.heads.len() > 1,
        summary,
    })
}
