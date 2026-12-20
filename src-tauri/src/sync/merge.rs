use super::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
        result.music_sources = self.sources(base, local, remote);
        for (platform, prefs) in &local.settings {
            let merged = if let Some(other) = remote.settings.get(platform) {
                self.preferences(
                    base.settings
                        .get(platform)
                        .unwrap_or(&Preferences::default()),
                    prefs,
                    other,
                )
            } else {
                prefs.clone()
            };
            result.settings.insert(*platform, merged);
        }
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

    // 分叉的两个云端版本可能各自携带对另一类设备偏好的修改。
    pub fn branch_settings(
        &mut self,
        base: Option<&Library>,
        current: &Library,
        other: &Library,
        local: &Library,
    ) -> BTreeMap<Platform, Preferences> {
        let mut preserved = other.settings.clone();
        for (key, left) in &current.settings {
            if local.settings.contains_key(key) {
                continue;
            }
            let Some(right) = other.settings.get(key) else {
                preserved.insert(*key, left.clone());
                continue;
            };
            let default = Preferences::default();
            let original = base.and_then(|v| v.settings.get(key)).unwrap_or(&default);
            let start = self.conflicts.len();
            let merged = self.preferences(original, left, right);
            let label = match key {
                Platform::Desktop => "桌面设置",
                Platform::Mobile => "手机设置",
            };
            for conflict in &mut self.conflicts[start..] {
                conflict.label = format!("{label} · {}", conflict.label);
            }
            preserved.insert(*key, merged);
        }
        preserved
    }

    fn preferences(
        &mut self,
        base: &Preferences,
        local: &Preferences,
        remote: &Preferences,
    ) -> Preferences {
        let mut out = local.clone();
        out.locale = self.field(
            "界面语言",
            &base.locale,
            &local.locale,
            &remote.locale,
            |v| v.clone().unwrap_or_else(|| "跟随系统".into()),
        );
        out.window_control_style = self.field(
            "窗口按钮样式",
            &base.window_control_style,
            &local.window_control_style,
            &remote.window_control_style,
            |v| match v {
                None => "跟随系统".into(),
                Some(crate::storage::WindowControlStyle::Macos) => "macOS".into(),
                Some(crate::storage::WindowControlStyle::Windows) => "Windows".into(),
            },
        );
        out.quality_priority = self.field(
            "音质优先级",
            &base.quality_priority,
            &local.quality_priority,
            &remote.quality_priority,
            |v| v.join(" → "),
        );
        for (key, name) in &mut out.platform_names {
            *name = self.field(
                &format!("平台名称 · {key}"),
                &base.platform_names[key],
                name,
                &remote.platform_names[key],
                Clone::clone,
            );
        }
        // 布尔值只有一个偏离基准的方向，任意一端改动即可采用。
        let flag = |b: bool, l: bool, r: bool| if l == b { r } else { l };
        out.power_save_blocker = flag(
            base.power_save_blocker,
            local.power_save_blocker,
            remote.power_save_blocker,
        );
        out.pause_on_device_change = flag(
            base.pause_on_device_change,
            local.pause_on_device_change,
            remote.pause_on_device_change,
        );
        out.max_output_channel_count = flag(
            base.max_output_channel_count,
            local.max_output_channel_count,
            remote.max_output_channel_count,
        );
        let (b, l, r) = (&base.lyrics, &local.lyrics, &remote.lyrics);
        out.lyrics = crate::storage::LyricSettings {
            show_translation: flag(b.show_translation, l.show_translation, r.show_translation),
            show_romanization: flag(
                b.show_romanization,
                l.show_romanization,
                r.show_romanization,
            ),
            swap_translation_and_romanization: flag(
                b.swap_translation_and_romanization,
                l.swap_translation_and_romanization,
                r.swap_translation_and_romanization,
            ),
            karaoke: flag(b.karaoke, l.karaoke, r.karaoke),
            playback_traditional: flag(
                b.playback_traditional,
                l.playback_traditional,
                r.playback_traditional,
            ),
            download_traditional: flag(
                b.download_traditional,
                l.download_traditional,
                r.download_traditional,
            ),
            status_bar: flag(b.status_bar, l.status_bar, r.status_bar),
        };
        out
    }

    fn sources(&mut self, base: &Library, local: &Library, remote: &Library) -> Vec<SourceScript> {
        if local.music_sources == base.music_sources || local.music_sources == remote.music_sources
        {
            return remote.music_sources.clone();
        }
        if remote.music_sources == base.music_sources {
            return local.music_sources.clone();
        }
        // A fresh import of today's release and an upgrade from an older release
        // can have different origins but identical content. Match both forms.
        let mut identities = BTreeMap::new();
        for source in base
            .music_sources
            .iter()
            .chain(&local.music_sources)
            .chain(&remote.music_sources)
        {
            if let Some(initial) = &source.initial_digest {
                identities.entry(&source.digest).or_insert(initial);
            }
        }
        fn key<'a>(
            source: &'a SourceScript,
            identities: &BTreeMap<&String, &'a String>,
        ) -> &'a str {
            identities
                .get(&source.digest)
                .map_or_else(|| source.identity(), |id| id.as_str())
        }
        fn by_identity<'a>(
            items: &'a [SourceScript],
            identities: &BTreeMap<&String, &'a String>,
        ) -> BTreeMap<&'a str, &'a SourceScript> {
            items
                .iter()
                .map(|source| (key(source, identities), source))
                .collect()
        }
        let b = by_identity(&base.music_sources, &identities);
        let l = by_identity(&local.music_sources, &identities);
        let r = by_identity(&remote.music_sources, &identities);
        if b.len() != base.music_sources.len()
            || l.len() != local.music_sources.len()
            || r.len() != remote.music_sources.len()
        {
            return self
                .choose("音乐源版本重叠", local, remote, |library| {
                    library
                        .music_sources
                        .iter()
                        .map(|s| format!("{} {}", s.name, s.version))
                        .collect::<Vec<_>>()
                        .join("、")
                })
                .music_sources
                .clone();
        }
        let common = |library: &Library| {
            library
                .music_sources
                .iter()
                .map(|source| key(source, &identities).to_owned())
                .filter(|id| {
                    b.contains_key(id.as_str())
                        && l.contains_key(id.as_str())
                        && r.contains_key(id.as_str())
                })
                .collect::<Vec<_>>()
        };
        let original = common(base);
        let left = common(local);
        let right = common(remote);
        let primary = if left == original {
            Side::Remote
        } else if right == original || left == right {
            Side::Local
        } else {
            self.choose("音乐源排序", Side::Local, Side::Remote, |side| match side {
                Side::Local => "本地顺序".into(),
                Side::Remote => "云端顺序".into(),
            })
        };
        let (first, second) = if primary == Side::Remote {
            (remote, local)
        } else {
            (local, remote)
        };
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        for item in first.music_sources.iter().chain(&second.music_sources) {
            let id = key(item, &identities);
            if !seen.insert(id) {
                continue;
            }
            let (before, left, right) =
                (b.get(id).copied(), l.get(id).copied(), r.get(id).copied());
            let selected = if left == right || left == before {
                right
            } else if right == before {
                left
            } else if let (Some(a), Some(c)) = (left, right)
                && a.digest == c.digest
                && a.source_url == c.source_url
                && a.name == c.name
                && a.description == c.description
                && a.author == c.author
                && a.homepage == c.homepage
                && a.version == c.version
                && a.enabled == c.enabled
                && a.allowed_platforms == c.allowed_platforms
                && a.auto_update == c.auto_update
            {
                if c.initial_digest.is_some() {
                    right
                } else if a.initial_digest.is_some() {
                    left
                } else {
                    right
                }
            } else {
                self.choose(
                    &format!("音乐源 · {}", item.name),
                    left,
                    right,
                    |source| {
                        source.map_or_else(
                            || "已删除".into(),
                            |s| {
                                format!(
                                    "{} · {} · {} · {}{}",
                                    s.name,
                                    s.version,
                                    if s.enabled { "已启用" } else { "已停用" },
                                    s.allowed_platforms.join(" / "),
                                    if s.auto_update {
                                        " · 自动更新"
                                    } else {
                                        ""
                                    }
                                )
                            },
                        )
                    },
                )
            };
            if let Some(source) = selected {
                result.push(source.clone());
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
