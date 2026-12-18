ALTER TABLE user_playlists ADD COLUMN sync_id TEXT;
UPDATE user_playlists SET sync_id = CASE kind WHEN 'liked' THEN 'liked' ELSE lower(hex(randomblob(16))) END;
CREATE UNIQUE INDEX idx_user_playlists_sync_id ON user_playlists(sync_id);
CREATE TRIGGER assign_sync_id AFTER INSERT ON user_playlists WHEN NEW.sync_id IS NULL
BEGIN
    UPDATE user_playlists SET sync_id = CASE NEW.kind WHEN 'liked' THEN 'liked' ELSE lower(hex(randomblob(16))) END WHERE id = NEW.id;
END;

CREATE TABLE sync_sources (
    id TEXT PRIMARY KEY,
    config TEXT NOT NULL,
    sealed_secret BLOB,
    base_revision TEXT,
    base_snapshot BLOB,
    synced_at INTEGER,
    automatic INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX idx_one_automatic_sync ON sync_sources(automatic) WHERE automatic = 1;

CREATE TABLE sync_backups (
    id INTEGER PRIMARY KEY,
    saved_at INTEGER NOT NULL,
    summary TEXT NOT NULL,
    digest TEXT NOT NULL,
    archive BLOB NOT NULL
);
