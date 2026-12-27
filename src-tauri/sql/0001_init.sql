-- ============================================================
-- 基线 schema：全局 identity + 全局 tag + 仓库 / 节点 / 笔记
-- 规则见 docs/backend-plan.md
-- ============================================================

-- ========== 身份 ==========
CREATE TABLE identity_type (
    code TEXT PRIMARY KEY
);
INSERT INTO identity_type (code) VALUES ('node'), ('note');

CREATE TABLE identity (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    type TEXT NOT NULL REFERENCES identity_type(code)
);
CREATE INDEX idx_identity_type ON identity(type);

-- ========== 标签 ==========
CREATE TABLE tag (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE
        CHECK (length(name) > 0
               AND name = trim(name, ' ' || char(9) || char(10) || char(13)))
);
CREATE INDEX idx_tag_name ON tag(name);

CREATE TABLE identity_tag (
    identity_id INTEGER NOT NULL REFERENCES identity(id) ON DELETE CASCADE,
    tag_id      INTEGER NOT NULL REFERENCES tag(id)      ON DELETE CASCADE,
    PRIMARY KEY (identity_id, tag_id)
);
CREATE INDEX idx_identity_tag_tag ON identity_tag(tag_id);

-- ========== 仓库 / 节点 ==========
CREATE TABLE store_house (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT    NOT NULL UNIQUE,
    count       INTEGER NOT NULL DEFAULT 0,
    path        TEXT    NOT NULL,              -- JSON 数组字符串 Vec<String>
    create_time TEXT    NOT NULL
);
CREATE INDEX idx_store_house_path ON store_house(path);

CREATE TABLE node (
    id             INTEGER PRIMARY KEY REFERENCES identity(id) ON DELETE CASCADE,
    store_house_id INTEGER REFERENCES store_house(id) ON DELETE SET NULL,
    hidden         INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    name           TEXT    NOT NULL,
    hash           TEXT    NOT NULL DEFAULT '',
    path           TEXT    NOT NULL UNIQUE,
    file_type      TEXT    NOT NULL DEFAULT '',
    create_time    TEXT    NOT NULL,
    total_minute   INTEGER NOT NULL DEFAULT 0,
    score          INTEGER NOT NULL DEFAULT 0,
    description    TEXT,
    last_time      TEXT
);
CREATE INDEX idx_node_path        ON node(path);
CREATE INDEX idx_node_name        ON node(name);
CREATE INDEX idx_node_store_house ON node(store_house_id);

-- ========== 笔记 ==========
CREATE TABLE note (
    id          INTEGER PRIMARY KEY REFERENCES identity(id) ON DELETE CASCADE,
    name        TEXT    NOT NULL,
    author      TEXT    NOT NULL DEFAULT '',
    path        TEXT    NOT NULL UNIQUE,       -- 相对 note 根目录，如 "12/content.json"
    create_time TEXT    NOT NULL,
    update_time TEXT    NOT NULL,
    -- 一本阅读材料至多一篇笔记；可空；删除 node 时只解绑、不删除 note
    node_id     INTEGER UNIQUE REFERENCES node(id) ON DELETE SET NULL
);
CREATE INDEX idx_note_name   ON note(name);
CREATE INDEX idx_note_author ON note(author);
CREATE INDEX idx_note_node   ON note(node_id);
