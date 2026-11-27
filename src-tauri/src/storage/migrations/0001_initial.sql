-- 创建收藏歌单表；该表保存用户收藏的外部歌单元数据快照。
CREATE TABLE IF NOT EXISTS favorite_playlists (
    -- 本地自增主键，只用于唯一标识数据库中的一条收藏记录。
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- 外部音乐平台的稳定标识，例如平台适配器暴露的短编号。
    provider_id TEXT NOT NULL,
    -- 外部平台上的歌单编号；与 provider_id 组合后定位一个外部歌单。
    remote_id TEXT NOT NULL,
    -- 歌单标题，用于在收藏列表中展示。
    title TEXT NOT NULL,
    -- 歌单作者或创建者；平台未提供时保存为空字符串。
    author TEXT NOT NULL DEFAULT '',
    -- 歌单简介；平台未提供时保存为空字符串。
    description TEXT NOT NULL DEFAULT '',
    -- 歌单包含的歌曲数量；平台未提供时保存为 0。
    song_count INTEGER NOT NULL DEFAULT 0,
    -- 歌单封面引用，以 JSON 文本保存统一后的封面描述；没有封面时为 NULL。
    cover_ref TEXT,
    -- 用户首次收藏该歌单的 Unix 时间戳，单位为秒。
    favorited_at INTEGER NOT NULL,
    -- 最近一次刷新该收藏快照的 Unix 时间戳，单位为秒。
    updated_at INTEGER NOT NULL,
    -- 同一音乐平台的同一个外部歌单只能收藏一次。
    UNIQUE (provider_id, remote_id)
);

-- 为收藏时间建立降序索引，提升按最近收藏时间读取列表的速度。
CREATE INDEX IF NOT EXISTS idx_favorite_playlists_favorited_at
    ON favorite_playlists (favorited_at DESC);

-- 创建音乐源表；保存用户导入的自定义源脚本及其管理状态。
CREATE TABLE IF NOT EXISTS music_sources (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    author TEXT NOT NULL DEFAULT '',
    version TEXT NOT NULL DEFAULT '',
    homepage TEXT NOT NULL DEFAULT '',
    -- 导入来源，仅允许 url 或 file。
    origin TEXT NOT NULL CHECK (origin IN ('url', 'file')),
    -- URL 导入时保存最终地址；本地导入时该列为 NULL。
    source_url TEXT,
    -- 本地导入时保存原始文件名；URL 导入时该列为 NULL。
    file_name TEXT,
    -- 自定义源脚本原文，消费逻辑不在当前存储层处理。
    script TEXT NOT NULL,
    -- 脚本 UTF-8 字节数，避免列表查询时重复读取大字段。
    script_bytes INTEGER NOT NULL,
    -- 是否参与后续音乐源选择；当前仅管理状态。
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    -- 用户排序优先级，数值越小越靠前。
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (
        (origin = 'url' AND source_url IS NOT NULL AND file_name IS NULL)
        OR
        (origin = 'file' AND source_url IS NULL AND file_name IS NOT NULL)
    )
);

-- 列表始终按用户排序读取，组合索引同时为顺序调整后的稳定结果提供支持。
CREATE INDEX IF NOT EXISTS idx_music_sources_order
    ON music_sources (sort_order ASC, id ASC);

-- 创建应用设置表；每个配置项单独一行，便于局部更新和后续扩展。
CREATE TABLE IF NOT EXISTS app_settings (
    -- 配置键使用命名空间，例如 general.locale。
    key TEXT PRIMARY KEY NOT NULL,
    -- 配置值统一保存为 JSON 文本，由 Rust 层按类型解析和校验。
    value_json TEXT NOT NULL
);

-- 用户歌单；“我喜欢的音乐”作为 kind=liked 的唯一系统歌单与普通歌单共用结构。
CREATE TABLE IF NOT EXISTS user_playlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('liked', 'custom')),
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    cover_mode TEXT NOT NULL DEFAULT 'auto' CHECK (cover_mode IN ('auto', 'track', 'custom')),
    cover_track_id INTEGER,
    custom_cover_data TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_user_playlists_liked
    ON user_playlists (kind)
    WHERE kind = 'liked';

CREATE INDEX IF NOT EXISTS idx_user_playlists_created_at
    ON user_playlists (created_at DESC, id DESC);

-- 歌单曲目保存完整播放元数据快照，离线时仍可展示并尝试按音乐源解析播放地址。
CREATE TABLE IF NOT EXISTS user_playlist_tracks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    playlist_id INTEGER NOT NULL REFERENCES user_playlists(id) ON DELETE CASCADE,
    provider_id TEXT NOT NULL,
    track_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL DEFAULT '',
    album TEXT NOT NULL DEFAULT '',
    duration_seconds INTEGER NOT NULL DEFAULT 0,
    cover_ref TEXT,
    playback_ref TEXT,
    added_at INTEGER NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE (playlist_id, provider_id, track_id)
);

CREATE INDEX IF NOT EXISTS idx_user_playlist_tracks_order
    ON user_playlist_tracks (playlist_id, sort_order ASC, id ASC);
