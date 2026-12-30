# 后端代码规范（Rust / Tauri）

适用范围：`src-tauri/` 下全部 Rust 代码与 `src-tauri/sql/`。

## 1. 目录与分层

```
src-tauri/
├─ sql/                 数据库迁移（sqlx::migrate!）
├─ src/
│  ├─ lib.rs            Tauri Builder 组装，只做插件/状态/协议/命令注册
│  ├─ commands/         命令适配层（薄）
│  ├─ services/         业务逻辑 + SQL（一个聚合一个模块）
│  ├─ model/            数据结构（Serialize/Deserialize/FromRow）
│  ├─ init/             启动初始化（数据库、日志、根目录…）
│  ├─ utils/            无状态工具函数
│  └─ plugins/          WASM 插件（feature = "plugins"，当前默认启用）
```

职责边界：

- **commands/**：只做"解包参数 → 调 service → `map_err(|e| e.to_string())`"。不写 SQL、不写业务分支、不直接操作文件。命令统一在 `commands/register.rs` 的 `handlers()` 注册，不散落在 `lib.rs`。
- **services/**：业务规则、事务边界、SQL 都在这里。返回 `Result<T, ServiceError>`。**不依赖 Tauri 类型**（`AppHandle`、`State`、`Window` 等只在 command 层出现）；需要应用目录/根路径时由 command 解析后作为参数传入。
- **model/**：只放数据结构和纯数据方法（如 `Node::new`），不放 SQL 和 IO。
- **init/**：只做启动期一次性装配。
- **utils/**：纯函数，不访问数据库、不读全局状态。

## 2. 命名

| 对象 | 规则 | 示例 |
| --- | --- | --- |
| 文件 / 模块 | `snake_case` | `note_service.rs`、`identity_tag/` |
| 结构体 / 枚举 / Trait | `PascalCase` | `NoteService`、`ServiceError` |
| 函数 / 变量 / 字段 | `snake_case` | `search_notes`、`store_house_id` |
| 常量 | `UPPER_SNAKE_CASE` | `ALLOWED_ORDER_BY` |
| 数据库表 | 单数 `snake_case` | `node`、`note`、`tag`、`identity_tag`、`store_house` |
| 数据库列 | `snake_case`，外键 `<实体>_id` | `store_house_id`、`node_id`、`tag_id` |
| Tauri 命令 | 动词 `snake_case`，前后端完全一致 | `search_nodes`、`bind_note_to_node` |
| 入参 DTO | `<动作><实体>Query` / `Create...` / `Update...` | `CreateNodeQuery`、`UpdateIdentityTags` |
| 出参 DTO | `<名词>Result` / 直接用 model | `ScanResult` |
| 序列化 | 字段一律 `snake_case`（不做 rename），与前端 TS 类型一致 | `create_time`、`total_minute` |
| 类型代码 | 小写单数 | `identity_type.code`: `node` / `note` |
| 测试函数 | 英文 `snake_case`，描述行为 | `delete_node_keeps_bound_note` |

约定：

- 入参结构体与其 service 放在同一模块（或紧邻的 `dto` 子模块），不要一份 DTO 全局混用；SQL 字段名与 model 字段名必须一致，靠 `sqlx::FromRow` 编译期之外也能一眼对上。
- 分页结构统一用 `services/pagination.rs` 的 `Pagination` + `push_pagination`，入参 `#[serde(flatten)] page: Option<Pagination>`。
- 用类型表达缺失：**不要用 `0` 表示"无"**，可空外键用 `Option<i64>`；布尔用 `bool`（SQLite 存 `INTEGER 0/1` 并加 `CHECK`）。

## 3. 错误处理

统一使用 `services/service_error.rs` 的 `ServiceError`：

| 场景 | 变体 |
| --- | --- |
| 入参非法（空名、绝对路径、非法排序字段等） | `Validation(String)` |
| 业务规则冲突（重名、一 book 已有 note 等 UNIQUE 冲突） | `Conflict(String)` |
| 目标不存在（按 id 查不到、type 不匹配） | `NotFound(String)` |
| sqlx 报错 | `Db(sqlx::Error)`（保留 `From<sqlx::Error>`） |
| 文件 IO / JSON 解析 / 第三方失败 | `External(String)` |

规则：

- 业务代码禁止 `unwrap()` / `expect()` / `panic!()`；仅测试和进程启动期的不可恢复不变量可用。
- 数据库唯一约束冲突在 service 内识别并转成 `Conflict` 带中文可读信息，不让 `Db(...)` 直接冒到界面。
- 不吞错：禁止 `let _ = ...` 忽略可能失败的重要写入，禁止把解析失败静默降级成默认值（参考 `store_house_service.rs` 的 `TryFrom` 写法）。
- 错误信息用中文，包含关键业务 id，不包含 SQL 原文。

## 4. 数据库与 SQL

- **迁移**：`sql/NNNN_描述.sql`（如 `0001_init.sql`），用 `sqlx::migrate!("./sql")` 编译期内嵌；**已提交的迁移文件不再修改**，改表就新增文件。旧开发库无 `_sqlx_migrations` 记录时直接重建，不写兼容脚本。
- 连接必须开启 `foreign_keys(true)`（`init/database.rs` 已配置）。测试连接同样开启。
- 多表写入（建 identity + 子表、扫描入库、改绑定 + 校验）必须放在一个事务里；事务内不要做慢 IO（文件读写放到提交前/后由 service 明确编排）。
- 所有值用绑定参数（`?` / `push_bind`）；排序字段只能来自白名单常量数组，经 `push_pagination` 校验。
- 动态 `IN (...)` 列表用 `QueryBuilder::separated(", ")`，不手工拼字符串。
- 删除实体只允许 `DELETE FROM identity WHERE id = ? AND type = ?`，由外键级联清理子表与 `identity_tag`；禁止直接 DELETE 子表留下孤儿 identity。
- 级联语义以 schema 为准并在注释里写明（如 `note.node_id REFERENCES node(id) ON DELETE SET NULL`）。
- 时间统一 `DateTime<Utc>` + RFC3339 文本存库。
- SQL 保持在 service / 查询构建函数里，command 和 model 不出现 SQL。

## 5. 异步与并发

- async 函数里禁止同步阻塞 IO（`std::fs::*`）；重 IO 放 `tokio::fs` 或 `spawn_blocking`。
- 不跨 `.await` 持锁；`RwLock`/`Mutex` 只在临界区内拷贝出需要的数据后释放（参考 `PluginManager` 的注释约定）。
- `AppState` 用 `app.manage(...)` 注册，命令通过 `State<'_, T>` 注入，不用全局静态可变状态。
- 后台任务用 `tauri::async_runtime::spawn` / `tokio::spawn`，失败必须记录日志。

## 6. 注释与日志

- 注释用中文；解释"为什么这样做/约束是什么"，不复述代码字面。
- `pub` 的 service 方法、有非直观约束的函数写简短文档注释（如外键级联、幂等语义、事务边界）。
- 注释掉的死代码一律删除，不留在文件里（历史交给版本库）；临时禁用功能用 `#[cfg(feature = "...")]` 或直接不注册命令。
- 日志用 `log` crate（`info! / warn! / error!`）；启动关键节点与失败路径打日志，普通 CRUD 成功路径不刷 `info!`；接口风格保持现有（可保留 ✅/❌ 前缀），但不在日志里输出敏感路径以外的用户隐私内容。

## 7. 测试

- 单元测试放在同文件 `#[cfg(test)] mod tests {}`；集成/跨模块测试放对应 service 文件。
- 建库统一用测试辅助 `test_pool()`：`sqlite::memory:` + `max_connections(1)` + `foreign_keys(true)`，通过 `sqlx::migrate!("./sql")` 建表。**禁止在测试里手写 `CREATE TABLE`**（避免与迁移漂移）。
- 每个测试自己建独立 pool；一个测试只验证一个行为；测试名说明行为和预期。
- 必须覆盖：正常路径、边界（空、重复、分页）、非法输入、级联/解绑副作用、事务回滚。
- 迁移动了 schema 就跑全量 `cargo test`；新增命令至少保证有对应 service 测试。

## 8. 格式与静态检查

- 配置见 `src-tauri/rustfmt.toml`（edition 2024、4 空格缩进、100 列、LF）。
- 提交前必跑：
  ```bash
  cd src-tauri
  cargo fmt
  cargo clippy --all-targets -- -D warnings
  cargo check
  cargo test
  ```
- `cargo check` / `clippy` 零 warning；未使用的 import、变量、死代码提交前删掉。
- 依赖版本：`Cargo.toml` 中关键依赖锁定小版本（现有风格 `=x.y.z`），升级单独提交并跑全量测试。
- 插件相关代码保持 `#[cfg(feature = "plugins")]` 门控；当前 `default = ["plugins"]`，同时保证 `cargo check --no-default-features` 可通过。
- Commit 粒度：一次提交只做一件事（schema、service、commands、测试分开），提交信息用祈使句概括改动。
