use super::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    #[default]
    Local,
    Remote,
}

#[derive(Serialize)]
pub struct Conflict {
    pub label: String,
    pub local: String,
    pub remote: String,
}

#[derive(Default)]
pub struct Merge<'a> {
    pub conflicts: Vec<Conflict>,
    pub answers: &'a [Side],
}

impl Merge<'_> {
    fn choose<T>(
        &mut self,
        label: &str,
        local: T,
        remote: T,
        describe: impl Fn(&T) -> String,
    ) -> T {
        let side = self
            .answers
            .get(self.conflicts.len())
            .copied()
            .unwrap_or_default();
        self.conflicts.push(Conflict {
            label: label.into(),
            local: describe(&local),
            remote: describe(&remote),
        });
        if side == Side::Local { local } else { remote }
    }

    fn field<T: Clone + PartialEq>(
        &mut self,
        label: &str,
        base: &T,
        local: &T,
        remote: &T,
        describe: impl Fn(&T) -> String,
    ) -> T {
        if local == base {
            remote.clone()
        } else if remote == base || remote == local {
            local.clone()
        } else {
            self.choose(label, local.clone(), remote.clone(), describe)
        }
    }

    pub fn library(&mut self, base: &Library, local: &Library, remote: &Library) -> Library {
        let mut result = Library::empty();
        for key in local
            .favorites
            .keys()
            .chain(remote.favorites.keys())
            .collect::<BTreeSet<_>>()
        {
            let (b, l, r) = (
                base.favorites.get(key),
                local.favorites.get(key),
                remote.favorites.get(key),
            );
            // 收藏同步的是成员关系，平台刷新的标题或曲目数不应撤销取消收藏。
            let keep = if b.is_some() { l.and(r) } else { l.or(r) };
            if let Some(item) = keep {
                result.favorites.insert(key.clone(), item.clone());
            }
        }
        for id in local
            .playlists
            .keys()
            .chain(remote.playlists.keys())
            .collect::<BTreeSet<_>>()
        {
            let (b, l, r) = (
                base.playlists.get(id),
                local.playlists.get(id),
                remote.playlists.get(id),
            );
            let selected = if l == r || r == b {
                l.cloned()
            } else if l == b {
                r.cloned()
            } else {
                match (b, l, r) {
                    (Some(before), Some(left), Some(right)) => {
                        Some(self.playlist(before, left, right))
                    }
                    _ => self.choose("歌单删除或版本冲突", l.cloned(), r.cloned(), |v| {
                        v.as_ref().map_or_else(
                            || "已删除".into(),
                            |p| format!("{} · {} 首", p.title, p.songs.len()),
                        )
                    }),
                }
            };
            if let Some(playlist) = selected {
                result.playlists.insert(id.clone(), playlist);
            }
        }
        result
    }

    fn playlist(&mut self, base: &Playlist, local: &Playlist, remote: &Playlist) -> Playlist {
        let mut out = base.clone();
        let name = &base.title;
        out.title = self.field(
            &format!("{name} · 歌单名称"),
            &base.title,
            &local.title,
            &remote.title,
            Clone::clone,
        );
        out.description = self.field(
            &format!("{name} · 简介"),
            &base.description,
            &local.description,
            &remote.description,
            Clone::clone,
        );
        out.cover = self.field(
            &format!("{name} · 封面"),
            &base.cover,
            &local.cover,
            &remote.cover,
            |cover| match cover {
                Cover::Auto => "自动封面".into(),
                Cover::Custom(id) => format!("自定义封面 {}", &id[..8]),
                Cover::Track(key) => format!("歌曲封面 {key}"),
            },
        );
        let keys = |p: &Playlist| p.songs.iter().map(Song::key).collect::<BTreeSet<_>>();
        let (b, l, r) = (keys(base), keys(local), keys(remote));
        let common = |p: &Playlist| {
            p.songs
                .iter()
                .map(Song::key)
                .filter(|k| b.contains(k) && l.contains(k) && r.contains(k))
                .collect::<Vec<_>>()
        };
        let (original, left, right) = (common(base), common(local), common(remote));
        let primary = if left == original {
            Side::Remote
        } else if right == original || left == right {
            Side::Local
        } else {
            self.choose(
                &format!("{name} · 歌曲排序"),
                Side::Local,
                Side::Remote,
                |side| {
                    if *side == Side::Local {
                        "本地顺序".into()
                    } else {
                        "云端顺序".into()
                    }
                },
            )
        };
        let (first, second) = if primary == Side::Remote {
            (remote, local)
        } else {
            (local, remote)
        };
        let mut seen = BTreeSet::new();
        out.songs = first
            .songs
            .iter()
            .chain(&second.songs)
            .filter(|song| {
                let k = song.key();
                (!b.contains(&k) || (l.contains(&k) && r.contains(&k))) && seen.insert(k)
            })
            .cloned()
            .collect();
        if let Cover::Track(key) = &out.cover
            && !seen.contains(key)
        {
            out.cover = Cover::Auto;
        }
        out
    }
}
