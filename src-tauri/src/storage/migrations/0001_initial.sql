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
