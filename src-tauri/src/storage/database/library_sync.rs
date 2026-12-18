use super::*;
use crate::sync::{
    Source, SourceConfig,
    model::{
        Archive, Backup, CORRUPT, Cover, Favorite, Library, MAX_ASSETS, Playlist, Song, decode,
        encode, hash, is_hex,
    },
};
use std::collections::BTreeMap;

type DbResult<T> = Result<T, StorageError>;
fn invalid(message: impl Into<String>) -> StorageError {
    StorageError::InvalidInput(message.into())
}

fn export(connection: &Connection) -> DbResult<Archive> {
    let mut library = Library::empty();
    let mut assets = BTreeMap::new();
    let mut statement = connection.prepare("SELECT id, sync_id FROM user_playlists ORDER BY id")?;
    let ids = statement.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut asset_size = 0;
    for row in ids {
        let (id, key) = row?;
        let p = user_playlist_by_id(connection, id)?;
        let mut cover = Cover::Auto;
        if let Some(data) = p.custom_cover_data {
            let digest = hash(data.as_bytes());
            if !assets.contains_key(&digest) {
                asset_size += data.len();
            }
            if asset_size > MAX_ASSETS {
                return Err(invalid("自定义封面合计超过 64 MiB"));
            }
            assets.insert(digest.clone(), data);
            cover = Cover::Custom(digest);
        }
        let mut songs = Vec::new();
        for t in list_user_tracks(connection, id, UserTrackOrder::Playlist)? {
            let track = UserTrackInput {
                provider_id: t.provider_id,
                track_id: t.track_id,
                title: t.title,
                artist: t.artist,
                album: t.album,
                duration_seconds: t.duration_seconds,
                cover: t.cover,
                playback: t.playback,
            };
            let song = Song {
                track,
                added_at: t.added_at,
            };
            if p.cover_track_id == Some(t.id) {
                cover = Cover::Track(song.key());
            }
            songs.push(song);
        }
        let created_at = if key == "liked" { 0 } else { p.created_at };
        library.playlists.insert(
            key,
            Playlist {
                title: p.title,
                description: p.description,
                created_at,
                cover,
                songs,
            },
        );
    }
    let mut statement=connection.prepare("SELECT id, provider_id, remote_id, title, author, description, song_count, cover_ref, favorited_at, updated_at FROM favorite_playlists")?;
    for row in statement.query_map([], favorite_from_row)? {
        let f = row?;
        library.favorites.insert(
            format!("{}:{}", f.provider_id, f.remote_id),
            Favorite {
                title: f.title,
                author: f.author,
                description: f.description,
                song_count: f.song_count,
                cover: f.cover,
                favorited_at: f.favorited_at,
                updated_at: f.updated_at,
            },
        );
    }
    Ok(Archive { library, assets })
}

fn valid_time(time: i64) -> bool {
    (0..=253402300799).contains(&time)
}

impl Library {
    pub fn validate(&self) -> DbResult<()> {
        if self.schema_version != 1 || !self.playlists.contains_key("liked") {
            return Err(invalid(CORRUPT));
        }
        for (key, p) in &self.playlists {
            if key == "liked" {
                if p.title != "我喜欢的音乐" || p.created_at != 0 || !p.description.is_empty()
                {
                    return Err(invalid(CORRUPT));
                }
            } else if !is_hex(key, 32) || p.songs.len() > MAX_PLAYLIST_TRACKS {
                return Err(invalid("歌单标识或歌曲数量超出限制"));
            }
            if clean_text(&p.title, "歌单名称", 120)? != p.title
                || p.description != clean_optional_text(&p.description, 2000)
                || !valid_time(p.created_at)
            {
                return Err(invalid(CORRUPT));
            }
            let mut keys = BTreeSet::new();
            for song in &p.songs {
                let row = prepare_user_track(song.track.clone())?;
                if row.provider_id != song.track.provider_id
                    || row.track_id != song.track.track_id
                    || row.title != song.track.title
                    || row.artist != song.track.artist
                    || row.album != song.track.album
                    || !valid_time(song.added_at)
                    || !keys.insert(song.key())
                {
                    return Err(invalid(CORRUPT));
                }
            }
            match &p.cover {
                Cover::Custom(id) if !is_hex(id, 64) => return Err(invalid(CORRUPT)),
                Cover::Track(id) if !keys.contains(id) => return Err(invalid(CORRUPT)),
                _ => {}
            }
        }
        for (key, f) in &self.favorites {
            let (provider, id) = key.split_once(':').ok_or_else(|| invalid(CORRUPT))?;
            if !matches!(provider, "kw" | "kg" | "tx" | "wy" | "mg")
                || clean_identifier(id, "收藏编号", 200)? != id
                || !valid_time(f.favorited_at)
                || !valid_time(f.updated_at)
                || f.author.chars().count() > 500
                || f.description.chars().count() > 2000
            {
                return Err(invalid(CORRUPT));
            }
            clean_text(&f.title, "收藏歌单", 500)?;
            encode_limited_json(f.cover.clone(), "收藏封面")?;
        }
        Ok(())
    }
}

fn apply(tx: &Transaction<'_>, before: &Archive, after: &Archive) -> DbResult<()> {
    after.library.validate()?;
    for key in before
        .library
        .playlists
        .keys()
        .filter(|key| !after.library.playlists.contains_key(*key))
    {
        tx.execute(
            "DELETE FROM user_playlists WHERE kind='custom' AND sync_id=?1",
            [key],
        )?;
    }
    for (key, p) in &after.library.playlists {
        if before.library.playlists.get(key) == Some(p) {
            continue;
        }
        let now = unix_now();
        let id = if key == "liked" {
            liked_playlist(tx)?.id
        } else {
            tx.query_row("INSERT INTO user_playlists(sync_id,kind,title,description,created_at,updated_at) VALUES (?1,'custom',?2,?3,?4,?5) ON CONFLICT(sync_id) DO UPDATE SET title=excluded.title,description=excluded.description RETURNING id",params![key,p.title,p.description,p.created_at,now],|r|r.get(0))?
        };
        tx.execute(
            "DELETE FROM user_playlist_tracks WHERE playlist_id=?1",
            [id],
        )?;
        let mut track_id = None;
        for (index, song) in p.songs.iter().enumerate() {
            insert_user_track(
                tx,
                id,
                &prepare_user_track(song.track.clone())?,
                song.added_at,
                index as i64,
            )?;
            if matches!(&p.cover,Cover::Track(k) if *k==song.key()) {
                track_id = Some(tx.last_insert_rowid());
            }
        }
        let (mode, data) = match &p.cover {
            Cover::Auto => ("auto", None),
            Cover::Track(_) => ("track", None),
            Cover::Custom(digest) => {
                let value = after
                    .assets
                    .get(digest)
                    .ok_or_else(|| invalid("存档缺少封面文件"))?;
                if hash(value.as_bytes()) != *digest {
                    return Err(invalid(CORRUPT));
                }
                ("custom", Some(validate_custom_cover(value)?))
            }
        };
        tx.execute("UPDATE user_playlists SET cover_mode=?1,cover_track_id=?2,custom_cover_data=?3,updated_at=?4 WHERE id=?5",params![mode,track_id,data,now,id])?;
    }
    if before.library.favorites != after.library.favorites {
        tx.execute("DELETE FROM favorite_playlists", [])?;
        for (key, f) in &after.library.favorites {
            let (provider, remote) = key.split_once(':').ok_or_else(|| invalid(CORRUPT))?;
            tx.execute("INSERT INTO favorite_playlists(provider_id,remote_id,title,author,description,song_count,cover_ref,favorited_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![provider,remote,f.title,f.author,f.description,f.song_count,encode_json(f.cover.clone())?,f.favorited_at,f.updated_at])?;
        }
    }
    Ok(())
}

fn backup(tx: &Transaction<'_>, archive: &Archive) -> DbResult<()> {
    let data = encode(archive).map_err(invalid)?;
    let summary =
        serde_json::to_string(&archive.library.summary()).map_err(|_| invalid(CORRUPT))?;
    tx.execute(
        "INSERT INTO sync_backups(saved_at,summary,digest,archive) VALUES(?1,?2,?3,?4)",
        params![unix_now(), summary, hash(&data), data],
    )?;
    tx.execute("DELETE FROM sync_backups WHERE id NOT IN (SELECT id FROM sync_backups ORDER BY id DESC LIMIT 10)",[])?;
    Ok(())
}

impl Database {
    pub fn sync_archive(&self) -> DbResult<Archive> {
        let conn = self.connection()?;
        let tx = conn.unchecked_transaction()?;
        let archive = export(&tx)?;
        tx.commit()?;
        Ok(archive)
    }
    pub fn sync_base(&self, id: &str) -> DbResult<Option<(String, Library)>> {
        let row:Option<(String,Vec<u8>)>=self.connection()?.query_row("SELECT base_revision,base_snapshot FROM sync_sources WHERE id=?1 AND base_revision IS NOT NULL",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        row.map(|(revision, bytes)| {
            let library: Library = decode(&bytes).map_err(invalid)?;
            library.validate()?;
            Ok((revision, library))
        })
        .transpose()
    }
    pub fn commit_sync(
        &self,
        before: &Archive,
        after: &Archive,
        source: &str,
        revision: &str,
    ) -> DbResult<()> {
        let snapshot = encode(&after.library).map_err(invalid)?;
        let conn = self.connection()?;
        let tx = conn.unchecked_transaction()?;
        if export(&tx)? != *before {
            return Err(invalid("同步期间本地有修改，请重新同步"));
        }
        if before.library != after.library {
            backup(&tx, before)?;
            apply(&tx, before, after)?;
        }
        if tx.execute(
            "UPDATE sync_sources SET base_revision=?1,base_snapshot=?2,synced_at=?3 WHERE id=?4",
            params![revision, snapshot, unix_now(), source],
        )? != 1
        {
            return Err(invalid("同步源已移除"));
        }
        tx.commit()?;
        Ok(())
    }
    pub fn sync_backups(&self) -> DbResult<Vec<Backup>> {
        let conn = self.connection()?;
        let mut stmt =
            conn.prepare("SELECT id,saved_at,summary FROM sync_backups ORDER BY id DESC")?;
        let mut backups = Vec::new();
        for row in stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)))? {
            let (id, saved_at, json) = row?;
            backups.push(Backup {
                id,
                saved_at,
                summary: serde_json::from_str(&json).map_err(|_| invalid(CORRUPT))?,
            });
        }
        Ok(backups)
    }
    pub fn restore_backup(&self, id: i64) -> DbResult<()> {
        let conn = self.connection()?;
        let tx = conn.unchecked_transaction()?;
        let (digest, data): (String, Vec<u8>) = tx.query_row(
            "SELECT digest,archive FROM sync_backups WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if hash(&data) != digest {
            return Err(invalid(CORRUPT));
        }
        let after: Archive = decode(&data).map_err(invalid)?;
        let before = export(&tx)?;
        backup(&tx, &before)?;
        apply(&tx, &before, &after)?;
        tx.execute("UPDATE sync_sources SET automatic=0", [])?;
        tx.commit()?;
        Ok(())
    }
    pub fn sync_sources(&self) -> DbResult<Vec<Source>> {
        let conn = self.connection()?;
        // Leave unsupported configurations intact for previous app versions.
        let mut stmt = conn.prepare(
            "SELECT id,config,automatic,synced_at,sealed_secret IS NOT NULL FROM sync_sources
             WHERE json_extract(config, '$.kind') IN ('webdav', 's3') ORDER BY rowid",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get::<_, String>(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
            ))
        })?;
        rows.map(|row| {
            let (id, json, automatic, synced_at, remembered) = row?;
            Ok(Source {
                id,
                config: serde_json::from_str(&json).map_err(|_| invalid(CORRUPT))?,
                automatic,
                synced_at,
                remembered,
                unlocked: false,
            })
        })
        .collect()
    }
    pub fn sync_secret(&self, id: &str) -> DbResult<Vec<u8>> {
        Ok(self.connection()?.query_row(
            "SELECT sealed_secret FROM sync_sources WHERE id=?1",
            [id],
            |r| r.get(0),
        )?)
    }
    pub fn save_source(
        &self,
        id: &str,
        config: &SourceConfig,
        sealed: Option<Vec<u8>>,
    ) -> DbResult<()> {
        let json = serde_json::to_string(config).map_err(|_| invalid(CORRUPT))?;
        self.connection()?.execute("INSERT INTO sync_sources(id,config,sealed_secret) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET sealed_secret=excluded.sealed_secret",params![id,json,sealed])?;
        Ok(())
    }
    pub fn remove_source(&self, id: &str) -> DbResult<()> {
        self.connection()?
            .execute("DELETE FROM sync_sources WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn insert_sync_sources<'a>(
        &self,
        sources: impl IntoIterator<Item = (&'a str, &'a SourceConfig, Option<&'a [u8]>)>,
    ) -> DbResult<()> {
        let conn = self.connection()?;
        let tx = conn.unchecked_transaction()?;
        for (id, config, sealed) in sources {
            let json = serde_json::to_string(config).map_err(|_| invalid(CORRUPT))?;
            tx.execute(
                "INSERT INTO sync_sources(id,config,sealed_secret) VALUES(?1,?2,?3)",
                params![id, json, sealed],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn set_automatic(&self, id: &str, enabled: bool) -> DbResult<()> {
        let conn = self.connection()?;
        let tx = conn.unchecked_transaction()?;
        if enabled {
            tx.execute("UPDATE sync_sources SET automatic=0", [])?;
        }
        tx.execute(
            "UPDATE sync_sources SET automatic=?1 WHERE id=?2",
            params![enabled, id],
        )?;
        tx.commit()?;
        Ok(())
    }
}
