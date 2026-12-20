ALTER TABLE music_sources ADD COLUMN allowed_platforms TEXT NOT NULL
    DEFAULT '["kw","kg","tx","wy","mg"]' CHECK(json_valid(allowed_platforms));
ALTER TABLE music_sources ADD COLUMN auto_update INTEGER NOT NULL DEFAULT 0
    CHECK(auto_update = 0 OR (auto_update = 1 AND origin = 'url'));
ALTER TABLE music_sources ADD COLUMN initial_digest TEXT;
