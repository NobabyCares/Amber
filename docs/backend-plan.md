# 后端重构方案（数据层 / 标签 / 笔记绑定）

> 范围：仅 `src-tauri`（Rust 后端 + SQLite schema）。前端代码本轮不改，WASM 插件本轮不实现，只做隔离保证 `cargo check` 通过。
> 已确认前提：
> - 旧代码/旧表可删，本地数据库可丢弃重建，不需要写数据迁移。
> - note ↔ node 是"一本阅读材料至多一篇笔记"（1:0..1），需要能由 node 反查 note id。
> - 删除 node **不能**删除 note；note 仍可独立存在。
> - 标签名：去首尾空白、大小写敏感、空名非法；未被引用的 tag 保留不自动清理。
> - 本轮不做插件、不做前端、不做 HTML 导出。

---

## 1. 目标与不变量

1. **全局 id**：`node.id`、`note.id` 都是 `identity.id` 的共享主键。一个 id 全局只属于一个实体，不会出现 node 和 note 撞 id。
2. **全局 tag**：只有一张 `tag` 表和一张 `identity_tag` 表，node/note 共用；任意 identity 可打多个 tag，任意 tag 可挂多个 identity。
3. **note 独立存在**：note 行本身不依赖 node 存在。note 与 node 的绑定是 note 上的一个**可空外键** `note.node_id`，`ON DELETE SET NULL`。删除 node 时绑定自动置空、note 保留；note 没绑定时也能正常增删改查、打标签。
4. **一书一笔记**：`note.node_id` 上加唯一约束（SQLite 中多行 NULL 不冲突），保证一个 node 至多被一篇 note 绑定。
5. **引用完整性**：所有关联都由外键保证，不出现指向已删除实体的悬空 id。
6. **单一数据来源**：note 正文文件位置以 `note.path`（相对 note 根目录）为准；迁移只由一份版本化迁移目录管理；测试用同一份迁移建库。

---

## 2. 最终 Schema

`src-tauri/sql/` 清空旧文件，改为 sqlx 版本化迁移目录，首个也是唯一基线文件 `0001_init.sql`：

```sql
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
        CHECK (length(name) > 0 AND name = trim(name, ' ' || char(9) || char(10) || char(13)))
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
    node_id     INTEGER UNIQUE REFERENCES node(id) ON DELETE SET NULL
);
CREATE INDEX idx_note_name ON note(name);
CREATE INDEX idx_note_author ON note(author);
CREATE INDEX idx_note_node ON note(node_id);
```

要点说明：

- **修复现有漂移**：`node.hidden` 补回；`store_house` 统一列名 `create_time`（旧的 `crate_time` 删除）；不再有 `nodes`/`tags`/`node_tags`/`notes` 这些旧表。
- **为什么 `note.node_id` 可以用外键**："note 可以独立存在" 只要求绑定可空、删除 node 不连带删除 note，外键 + `ON DELETE SET NULL` 正好满足，还免去了悬空 id 的可能。
  - 删除 node 走 `DELETE FROM identity WHERE id = ? AND type = 'node'` → 级联删 `node` 行 + `identity_tag` 行 → SQLite 继续触发 `note.node_id = NULL`，note 和它的标签都保留。
  - 反查：`SELECT id FROM note WHERE node_id = ?`，由于有 UNIQUE 索引，至多一条。
  - 绑定到已有笔记的 node：唯一约束报冲突，服务层转成 `ServiceError::Conflict("该书籍已有笔记")`。
- **为什么 `node_id` 放在 note 上而不是独立关联表**：需求是 1:0..1 且需要"按 node 找 note 的 id"，放 note 上最简单。如果以后要一条 note 关联多本书/记录绑定时间或摘录位置，再迁移到 `note_node` 关联表（届时加一个迁移文件即可）。
- **`store_house_id`** 改为可空 + `ON DELETE SET NULL`（之前 `DEFAULT 0` 且无仓库时写 0，无法建外键）。对应 Rust 模型 `Node.store_house_id: Option<i64>`。前端类型同步留到前端阶段。
- **路径字段语义**：
  - `node.path`：扫描到的本地文件绝对路径（UNIQUE，重复扫描更新同一行）。
  - `note.path`：相对 note 根目录的路径，由服务层生成 `"{note.id}/content.json"`。文件名与标题解耦，重命名笔记不动文件。
- **时间字段**：统一 RFC3339 文本（sqlx `DateTime<Utc>` 读写）。

---

## 3. 迁移与初始化

- `Cargo.toml` 给 sqlx 增加 `migrate` feature（`sqlx::migrate!("./sql")` 编译期内嵌迁移）。
- `init/database.rs`：
  1. 打开连接池（保留现有 WAL / foreign_keys / busy_timeout 设置）。
  2. **旧库处理**：如果数据库已有表但没有 `_sqlx_migrations`（旧开发库），直接删除 `read_note.db`、`-wal`、`-shm` 后重建。数据已确认可弃。
  3. `sqlx::migrate!("./sql").run(&pool)`。
  4. 同时初始化默认 note 根目录：`app_data_dir/notes`（仍保留 `set_note_root` 允许改路径；不再要求必须先调用它）。
- 删除 `src-tauri/src/db/`（`init_db.rs` 是未使用的重复实现）。
- 测试辅助函数 `test_pool()`：`sqlite::memory:` + `max_connections(1)` + `foreign_keys(true)` + 跑同一份 `sqlx::migrate!("./sql")`。所有单测不再手写 DDL，避免再次漂移。

---

## 4. 清理清单（删除 / 重写）

| 路径 | 处理 |
| --- | --- |
| `src-tauri/sql/*.sql`（11 个旧文件） | 删除，替换为 `sql/0001_init.sql` |
| `src-tauri/src/db/` | 删除（重复且未被调用的初始化） |
| `src-tauri/src/services/node_tag_service.rs` | 删除（操作旧表 `tags`/`node_tags`） |
| `src-tauri/src/services/query_build/` | 删除（旧查询构建，引用了不存在的 `nodes.crate_time` 等） |
| `src-tauri/src/services/dto/` | 删除（旧 DTO，被 `node_tag_service` 使用；新的入参结构放在各自 service 模块内，与现有 `note_service.rs` 风格一致） |
| `src-tauri/src/services/pagination.rs`、`services/utils_build.rs` | 合并到 `services/pagination.rs`，只留一份 `Pagination` + `push_pagination` |
| `src-tauri/src/model/node_tag.rs`、`model/note_tag.rs` | 删除 |
| `src-tauri/src/commands/node_tag.rs` | 删除（与 `identity_tag.rs` 的 `get_tags` 重名且调旧表） |
| `src-tauri/src/commands/plugin.rs` 之外无 | 插件相关见第 7 节，先门控不删 |
| `model/*`、`services/*` 中未使用的 import | 清掉（`cargo check` 目前有 24 条 warning） |

保留并改造：`model/{node,note,store_house,tag}.rs`、`services/{tag_service,node_service,note_service,store_house_service,file_service,identity_tag/*,service_error}.rs`、`utils/file.rs`、`init/{database,logger,note,webview2}.rs`。

---

## 5. 服务层设计

通用约定：

- 所有写操作走事务（`pool.begin()`），要么全成要么全败。
- 所有删除实体都通过 `DELETE FROM identity WHERE id = ? AND type = ?` 完成，靠级联清理子表与 `identity_tag`；先校验 type 不匹配返回 `NotFound`/`Validation`，防止误删错类型。
- 标签输入统一 `normalize_tag_name(&str) -> Result<String, ServiceError>`：`trim()` 后空串报 `Validation`。插入用 `INSERT ... ON CONFLICT(name) DO UPDATE SET name = excluded.name RETURNING id`（现有写法可保留，幂等）。
- SQLite 唯一约束冲突在 service 内映射为 `ServiceError::Conflict`，其它仍为 `Db`。

### 5.1 TagService

- `insert(name: &str) -> Result<Tag>`（保留幂等，返回完整 `Tag` 而不只是 id 也可以；保持现有 `insert_tag(tag: Tag) -> i64` 签名兼容前端）。
- `search_tags(q: &TagQuery)`：保留现有过滤、分页、排序白名单。
- `delete(id: i64) -> Result<()>`：不存在报 `NotFound`；`identity_tag` 级联删除。

### 5.2 IdentityTagService（沿用 `services/identity_tag/`）

保留现有四个入口，全部注册为命令：

- `tags_of_identity(identity_id)` → `Vec<Tag>`。
- `identities_of_tag(tag_id, types?)` → 按类型返回 `{ "node": [...], "note": [...] }`（沿用 `IdentityKind` 注册表，加类型只加一个 kind 文件）。
- `update_for_identity(identity_id, add_tag_ids, remove_tag_ids)`：一个事务内批量增删。
- `update_for_tag(tag_id, add_identity_ids, remove_identity_ids)`。
- 写前校验 identity 存在（外键也会拦，但服务层先给出明确错误）。
- 已知局限（本轮接受）：按 tag 反查时各类型分别分页，无法跨类型统一排序；等前端有"全部条目"视图时再加统一的 `entity` 投影或 UNION 查询。

### 5.3 NodeService

- `search_nodes(q)`：表名 `node`，输出 `Node`。
- `scan_and_save(q)`（`upload_node`）：保持现有逻辑（扫描 → 事务内 upsert 仓库 → 逐条 upsert node → 回写仓库 count）。
  - 新节点：`INSERT INTO identity(type) VALUES('node') RETURNING id` → 用该 id 插 `node`。
  - 已存在（按 `path`）：只 UPDATE `node` 字段，**identity id 不变**，所以已打的 tag、绑定的 note 都不会丢。
- `delete_node(id)`：
  1. 事务内 `DELETE FROM identity WHERE id = ? AND type = 'node'`；
  2. 重算受影响仓库的 `count`；
  3. 提交。note 由外键自动解绑，不动 note 文件。
- `bind` 相关不放这里，放 NoteService（见下）。
- 模型：`Node.store_house_id` 改 `Option<i64>`，`hidden: bool` 保留（sqlx 对 SQLite INTEGER 0/1 ↔ bool 可读写）。

### 5.4 NoteService

笔记生命周期分"元数据（DB）"和"正文（文件）"两部分，入口统一在 NoteService，文件 IO 交给 FileService：

- `create_note(q: {name, author?}) -> Note`：
  1. 事务内 `INSERT INTO identity(type) VALUES('note') RETURNING id`；
  2. 生成 `path = "{id}/content.json"` 与时间戳，插 `note`；
  3. 提交后由 FileService 写入空正文文件（如写文件失败，删除刚建的 identity 回滚，返回 `External`）。
- `get_note(id)` / `search_notes(q)`：查 `note` 元数据。
- `load_note(id) -> NoteData { id, name, content }`：按 `note.path` 拼绝对路径读文件；文件不存在返回空内容（可选：顺手创建空文件）。
- `save_note(id, content)`：
  1. 校验 note 存在；
  2. FileService 原子写（写同目录临时文件 → `rename`）到 `note.path`；
  3. `UPDATE note SET update_time = ? WHERE id = ?`。
- `delete_note(id)`：事务内 `DELETE FROM identity WHERE id = ? AND type = 'note'`（级联删 `note` + `identity_tag`），提交后 best-effort 删除该 note 的目录 `root/<id>/`；目录删除失败不影响成功返回（记日志）。
- 绑定（一书一笔记）：
  - `bind_note_to_node(note_id, node_id)`：`UPDATE note SET node_id = ? WHERE id = ?`；target 不存在按外键/预检查报 `NotFound`；`UNIQUE(node_id)` 冲突映射为 `Conflict("该书籍已有笔记")`。
  - `unbind_note(note_id)`：`UPDATE note SET node_id = NULL WHERE id = ?`。
  - `note_of_node(node_id) -> Option<Note>`：`SELECT * FROM note WHERE node_id = ?`（`node_id` 为 NULL 入参直接报 `Validation`，避免匹配到未绑定笔记）。
- 不再有旧 `insert(InsertNoteQuery)` 的"按 path upsert"语义，改为显式 `create_note`。

### 5.5 FileService

- 所有路径来自 `note.path`（相对根目录），用 `safe_join(root, rel_path)` 防穿越：拒绝绝对路径、`..`、空段。
- 保留 `set_note_root` 命令；`get_note_root` 优先用已设置的值，未设置时用启动时写入的默认根目录 `app_data_dir/notes`（启动时顺便 `create_dir_all`）。
- 移除现有"按 `id/name` 现算路径"的逻辑。

### 5.6 StoreHouseService

- 沿用现有实现；`path` 以 JSON 字符串存 `Vec<String>`，读出用 `TryFrom` 报错。
- 命令：`search_store_house`；可选加 `delete_store_house`（`node.store_house_id` 由外键置 NULL）。

---

## 6. 命令层（`commands/` + `register.rs`）全量注册

`commands/` 只做参数转发和错误映射（`ServiceError -> String`）。本轮统一注册：

| 模块 | 命令 | 说明 |
| --- | --- | --- |
| `tag.rs` | `insert_tag`, `search_tags`, `delete_tag` | `Tag` 查询 |
| `identity_tag.rs` | `get_tags`(identity→tags), `get_identity`(tag→各类型), `update_for_tag`, `update_for_identity` | 补注册后两个 |
| `node.rs` | `search_nodes`, `upload_node`, `delete_node` | |
| `note.rs` | `create_note`, `get_note`, `search_notes`, `load_note`, `save_note`, `delete_note`, `bind_note_to_node`, `unbind_note`, `note_of_node` | 原 `insert` 改名 `create_note` |
| `store_house.rs` | `search_store_house` | |
| `note_root`（可在 `note.rs` 或 `init/note.rs` 旁新增 command） | `set_note_root` | 原有但从未注册 |
| plugin | 本轮不注册 | 见第 7 节 |

入口参数结构体沿用蛇形字段 + `#[serde(flatten)]` 分页（与现有前端调用约定一致）。旧的 `UpdateNodeTagsQuery` / `UpdateTagNodesQuery` 等类型随 `dto` 一并删除；`src/api/node_tag.ts` 等前端调用将由前端阶段改用上面这些命令。

---

## 7. 插件隔离（不改插件逻辑，让 `cargo check` 过）

当前 `cargo check` 的 6 个 error 全部在插件相关文件：

- `init/plugins.rs`：`PluginManager::new` 返回 `Result`，`scan` 方法不存在。
- `plugins/plugin_manager.rs`、`plugin_wasm_host.rs`、`plugin_scanner.rs`：未完成的半成品（`Config`/`Val` 未导入、`PluginEntry.wasm_path` 字段不存在等）。

处理方式：

- `Cargo.toml` 增加 feature：`[features] default = [] plugins = []`。
- `lib.rs`：`#[cfg(feature = "plugins")] mod plugins;`、`#[cfg(feature = "plugins")] mod init_plugin_state` 的调用（`init/mod.rs` 里 `plugins` 模块同样门控）；`commands/mod.rs` 的 `plugin` 模块与 `register.rs` 的引用一并门控。
- `utils/plugin_ui_protocol.rs` 与插件模块无依赖，保留不动（协议注册可留着）。
- 效果：默认构建不编译插件代码；以后修插件时按需开 `--features plugins`。前端调用插件命令在本轮会报"命令不存在"，属于已知情况，前端阶段再处理。

---

## 8. 测试计划

全部用 `test_pool()`（真实迁移 + 内存单连接 + 外键开启），替换现有手写建表的测试脚手架：

**迁移**
- 迁移后 `node` 含 `hidden`、`store_house` 含 `create_time`；旧表不存在。

**identity / tag**
- node 和 note 的 id 来自同一 `identity` 序列，不冲突（现有 `node_service`/`note_service` 测试保留语义，改用新脚手架）。
- tag 插入幂等、去空白、空名报 `Validation`、大小写不同视为不同 tag。
- `update_for_identity` / `update_for_tag` 增删幂等；`tags_of_identity`、`identities_of_tag` 同时返回 node 与 note；`types` 过滤生效。
- 删除 tag 级联清空 `identity_tag`，不删实体。
- 删除 identity 后其 `identity_tag` 被清理。

**note ↔ node 绑定**
- 新建 note 后可独立存在（`node_id IS NULL`），可打标签。
- `bind_note_to_node` 后 `note_of_node` 返回该 note id；未绑定的 node 返回 `None`。
- 同一 node 绑定第二篇 note 失败（Conflict）。
- 已绑定 note 改绑另一个空闲 node 成功；改绑已占用 node 失败。
- 删除 node：node 行、identity 行、node 的 tags 都删掉；note 行仍在、`node_id` 变 NULL、note 的 tags 仍在、笔记文件仍在。
- 删除 note：note 行、identity 行、tags 关联删掉；node 不受影响；note 目录被清理。
- 扫描重导入同一路径的 node：identity id 不变，原有 tag 和绑定 note 不变。

**文件 / 服务**
- `save_note` 写入 `note.path` 对应文件、刷新 `update_time`；`load_note` 读回一致。
- `save_note` 的 id 不存在报 `NotFound`；`safe_join` 拒绝 `../` 与绝对路径。
- 旧库（有表无 `_sqlx_migrations`）被识别并重建。

验收：`cargo check` 零 error、测试通过、`cargo test` 跑通。

---

## 9. 实施顺序

1. **P0 编译恢复与清理**：feature 门控插件；删除第 4 节列出的旧文件/旧模块；修模块声明与未使用 import。
2. **P1 Schema 与迁移**：新增 `0001_init.sql`、sqlx `migrate` feature、旧库重建逻辑、`test_pool()`。
3. **P2 模型与服务**：模型字段调整（`Node.store_house_id: Option<i64>`）；重写 `tag_service` / `identity_tag` / `note_service` / `node_service` / `file_service` / `store_house_service`。
4. **P3 命令注册**：按第 6 节补齐并统一在 `register.rs`。
5. **P4 测试**：按第 8 节补齐并全部通过。

## 10. 本轮明确不做

- 前端页面与 `src/api` 适配（命令改名/增减之后，前端测试页会失效，下一阶段同步）。
- WASM 插件修复与插件数据库。
- 跨类型统一的标签列表查询/排序。
- Tiptap JSON 校验、Markdown、HTML 导出。
- 标签重命名、标签层级、未使用标签自动清理。
