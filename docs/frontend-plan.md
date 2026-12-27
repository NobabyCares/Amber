# 前端方案（Vue 3 + Tauri 2 三端桌面）

> 范围：`src/` 前端重构 + 必要的 Tauri 壳配置（窗口、官方 dialog 插件）。后端业务命令以现有 `commands/register.rs` 为准；方案里标注"待补"的命令来自 `docs/backend-plan.md`，后端补齐前对应功能显示为禁用态。
> "三端"按 Windows / macOS / Linux 桌面理解（WebView2 / WKWebView / WebKitGTK），同时保证窄窗口可用。不涉及移动端。
> 遵循 `docs/standards/frontend.md`。

---

## 1. 现状与目标

现状：`App.vue` 是一排测试页切换按钮；`config/route.ts` 静态映射；页面是 Tag/NodeTag/Tiptap/Plugin/ScanImport 等验证页；没有路由、状态管理、设计系统；`api/` 里还留着已删除的旧命令和未注册的插件命令；类型与后端已有偏差（`store_house_id: number` 应为 `number | null`，`StoreHouse.crate_time` 拼写与后端不符）。

目标：一个可日常使用的阅读 + 笔记桌面应用：

1. **书库**：仓库（StoreHouse）与扫描导入、节点（Node）列表、搜索、详情、用系统程序打开原文件。
2. **标签**：全局标签的新建/搜索/删除，给任意 node/note 打标签、取消标签，按标签筛选节点和笔记。
3. **笔记**：每个 node 至多一篇笔记；从 node 详情直接打开/新建并绑定；Tiptap 编辑正文、自动保存；笔记也可以不绑定任何 node 单独存在。
4. **设置**：笔记根目录设置、主题（浅色/深色/跟随系统）、阅读字号。
5. 三端一致的视觉、交互与响应式布局；未完成/未注册的插件能力不出现在导航中。

废弃 `src/view/*Test.vue`、`config/route.ts`、CodeMirror 相关文件（`editor/`）由新结构替代；Tiptap 插件节点相关代码（`editor_extensions/`、`plugins/`）保留但不接入主导航，等插件阶段再启用。

---

## 2. 技术选型（只加稳定、主流依赖）

保留现有：Vue `^3.5`、TypeScript 5.6、Vite 6、Tiptap `3.32.x`、`@tauri-apps/api 2.12.x`、`@tauri-apps/plugin-opener 2.7.x`。

新增依赖（全部选当前大版本的最新稳定版并锁定到 `pnpm-lock.yaml`）：

| 依赖 | 用途 | 选择理由 |
| --- | --- | --- |
| `vue-router@^4` | 页面路由（hash 模式，WebView 内无刷新问题） | Vue 官方 |
| `pinia@^3` | 跨页面状态（当前库、选中节点、标签缓存、主题） | Vue 官方，类型好 |
| `element-plus@^2` + `@element-plus/icons-vue@^2` | 按钮/输入/弹窗/下拉/消息提示/骨架屏等基础组件 | Vue 3 生态使用最广、桌面风格、主题可用 CSS 变量覆盖；三端 WebView 兼容已验证 |
| `@tauri-apps/plugin-dialog@^2`（前端）+ `tauri-plugin-dialog = "2"`（Rust） | 选择文件夹（扫描导入、笔记根目录） | Tauri 官方插件 |

不引入：axios（用 Tauri `invoke`）、loadsh、组件内 SCSS 预处理器（Element Plus 主题走 CSS 变量）、额外图标库、自动导入插件（显式 import 更清晰）。日期格式化用原生 `Intl.DateTimeFormat`。

Tauri 壳改动（仅此两处，不改业务命令）：
- `Cargo.toml` 加 `tauri-plugin-dialog`，`lib.rs` 注册 `.plugin(tauri_plugin_dialog::init())`；`capabilities/default.json` 加 `"dialog:default"`。
- `tauri.conf.json` 窗口设 `minWidth: 860, minHeight: 560`、默认 `1200×780`；保持系统原生标题栏（三端行为一致，避免自绘标题栏的拖拽/按钮位置差异）。

---

## 3. 视觉系统（Design Tokens）

样式全部走 CSS 变量，定义在 `src/styles/tokens.css`，Element Plus 变量（`--el-color-primary` 等）映射到同一套 token。默认浅色，`<html data-theme="light|dark">` 切换并持久化到 `localStorage`；默认跟随系统 `prefers-color-scheme`。

**浅色（阅读纸面风）**

| token | 值 | 用途 |
| --- | --- | --- |
| `--bg-app` | `#F4F5F7` | 窗口底色 |
| `--bg-surface` | `#FFFFFF` | 卡片/面板 |
| `--bg-subtle` | `#F8F9FB` | 侧栏、表头、输入底 |
| `--bg-hover` | `#EEF2F7` | 悬浮态 |
| `--bg-paper` | `#FDFCF9` | 阅读/编辑正文纸面 |
| `--border` | `#E3E6EB` | 常规边框/分割线 |
| `--border-strong` | `#CDD3DC` | 聚焦/强调边框 |
| `--text` | `#1C2430` | 主文字 |
| `--text-secondary` | `#566172` | 次要文字 |
| `--text-muted` | `#8A94A6` | 占位/时间 |
| `--primary` | `#3B6FF5` | 主操作（与现有插件蓝同一色系） |
| `--primary-hover` | `#2B5CE0` | 主操作悬浮 |
| `--primary-soft` | `#EBF1FF` | 选中项、标签底 |
| `--success` | `#1E9E6A` | 成功 |
| `--warning` | `#C77A12` | 提醒 |
| `--danger` | `#D64545` | 删除/错误 |
| `--tag-bg` | `#EEF0FF` / 文字 `#4A55C7` | 标签胶囊 |

**深色**

`--bg-app #0F1218`、`--bg-surface #171B22`、`--bg-subtle #131720`、`--bg-hover #212834`、`--bg-paper #151920`、`--border #2A313D`、`--border-strong #3A4352`、`--text #E7EAF0`、`--text-secondary #A6AFBF`、`--text-muted #6F7A8C`、`--primary #6C97FF`、`--primary-hover #82A8FF`、`--primary-soft #1D2A47`、`--success #3CC58D`、`--warning #E0A040`、`--danger #F06A6A`、`--tag-bg #232B4A` / 文字 `#B8C3FF`。

**字体与排版**
- 界面字体系统栈：`-apple-system, "SF Pro Text", "Segoe UI", "PingFang SC", "Microsoft YaHei UI", "Noto Sans CJK SC", "Source Han Sans SC", system-ui, sans-serif`（不打包字体，三端各有可用回退）。
- 正文字体：`"Noto Serif CJK SC", "Songti SC", "SimSun", Georgia, serif`（阅读/笔记正文可在设置里切回无衬线）。
- 字号阶梯：12 / 13 / 14（基准）/ 16 / 20 / 24；行高正文 1.75，界面 1.5。
- 圆角：控件 6px、卡片 10px、胶囊 999px；阴影只用两档（`0 1px 2px rgba(16,24,40,.06)`、弹层 `0 12px 32px rgba(16,24,40,.18)`）。
- 间距用 4 的倍数（4/8/12/16/20/24/32）；正文阅读宽度上限 `720px`。

**三端兼容注意（WebKitGTK / WKWebView 也要过）**
- 不用 `field-sizing: content`（现有 `PluginView.vue` 用了，Linux/macOS 不生效），textarea 自增高用 JS `scrollHeight`；
- 不用 `:has()` 做关键布局，不依赖 CSS 嵌套；自定义滚动条用 `::-webkit-scrollbar`（三端 WebView 均支持）；
- 所有交互关键信息不靠颜色单独表达；`@media (prefers-reduced-motion: reduce)` 关闭过渡；
- 快捷键修饰键按平台显示 `⌘`（macOS）/`Ctrl`（Windows/Linux），逻辑统一 `event.metaKey || event.ctrlKey`；
- 用 CSS Grid/Flex + `min-width:0` 处理截断，不写死像素宽度；路径拼接/文件选择全部交给 Rust 与 dialog 插件，前端不拼路径。

---

## 4. 布局与页面

### 4.1 应用外壳（`layouts/AppShell.vue`）

三栏结构（CSS Grid）：

```
┌──────────┬──────────────────────────────────────────────┐
│ Sidebar  │ Topbar：面包屑/当前标题 + 操作按钮（扫描、主题） │
│ 232px    ├───────────────┬──────────────────────────────┤
│ 书库      │ ListPane      │ DetailPane / Workspace       │
│ 标签      │ 340px 条目列表 │ 详情 / 笔记编辑器（自适应）      │
│ 搜索      │               │                              │
│ ─────    │               │                              │
│ 设置      │               │                              │
└──────────┴───────────────┴──────────────────────────────┘
```

响应式断点：
- `≥ 1200px`：三栏全显，侧栏 232px、列表 340px、详情自适应。
- `900–1199px`：侧栏折叠为 56px 图标栏（可悬停展开为浮层）；列表 + 详情两栏。
- `< 900px`：单栏栈式，列表 ↔ 详情通过路由切换，顶部出现返回按钮（保证 860px 最小窗口下仍可用）。

导航项：`书库`、`标签`、`搜索`（`Ctrl/⌘+K` 直达全局搜索框）、底部 `设置`。当前路由高亮用 `--primary-soft` 底 + 左侧 3px `--primary` 指示条。

### 4.2 书库页 `/library`

- 左侧 ListPane：按仓库（StoreHouse）分组的 Node 列表；顶部仓库下拉筛选 + 搜索框（`search_nodes` 的 `keyword`/`name`，300ms 防抖）+ 排序（名称/时间）。条目显示文件名、类型徽标、时间、标签小圆点；空状态引导"扫描导入"。
- 顶部主按钮 `扫描导入` 打开 `ScanImportDialog`：
  1. 「选择文件夹」调用 dialog 插件多选目录；「仓库名称」默认取所选文件夹名；「文件类型」用可增删的 chips（默认 `pdf, epub, txt, md`，提示留空=全部）；「最小体积 KB」可选。
  2. 提交调 `upload_node`（`CreateNodeQuery { name, path[], file_type[], file_size }`），按钮进入 loading，完成后 toast 展示 `scanned/inserted/skipped` 并刷新仓库与列表。
- 选中条目右侧 DetailPane：
  - 头部：文件名（超长省略 + title）、路径（可复制）、类型、大小/时长、添加时间。
  - 操作：`打开文件`（`@tauri-apps/plugin-opener` 的 `openPath`，由 node.path 打开）、`写笔记 / 打开笔记`、`删除`（待补 `delete_node`，后端补齐前隐藏）。
  - 标签区：`TagInput` 胶囊编辑（见 4.4）。
  - 笔记区：通过 `note_of_node(node.id)`（待补）显示绑定笔记标题/更新时间，没有则显示"新建笔记"。

### 4.3 标签页 `/tags`

- 左侧 ListPane：标签搜索（`search_tags`，支持按名称模糊）、新建标签（输入框回车调 `insert_tag`）、每个标签显示名称；选中标签后右侧显示 `get_identity(tag_id)` 返回的 `{ node: Node[], note: Note[] }` 两个分组列表，点击条目跳到对应书库/笔记详情。
- 删除标签（待补 `delete_tag`，后端补齐前隐藏；集成后需确认弹窗，提示会从所有节点/笔记上移除该标签）。
- 标签重命名本轮不做。

### 4.4 标签编辑组件 `components/common/TagInput.vue`

- 展示当前 identity 的标签胶囊（`get_tags({ identity_id })`），每个胶囊带 `×`。
- 输入框聚焦时下拉候选（`search_tags({ name: 输入 })`，200ms 防抖，最多 20 条）；回车/点击：
  - 已有标签 → `update_for_identity({ identity_id, add_tag_ids: [id], remove_tag_ids: [] })`；
  - 输入的是新名字 → 先 `insert_tag({ id: 0, name })` 拿 id，再 `update_for_identity`。
  - 已有同名标签去重不重复添加；空白输入忽略。
- 移除：`update_for_identity({ identity_id, remove_tag_ids: [id] })`。
- 乐观更新：先改本地 store，失败回滚并 `ElMessage.error(String(e))`。
- node 用 `node.id`、note 用 `note.id` 作为 `identity_id`（全局唯一，不需要传类型）。

### 4.5 笔记工作区 `/notes/:id?`

- 没有绑定也可独立存在：`/notes` 显示全部笔记（`search_notes`）；从 node 详情点"写笔记"时：
  - 无绑定笔记：`insert({ name, path, author })` 建笔记（当前后端签名；标题默认 `"<node.name> 笔记"`），绑定调用 `bind_note_to_node(note_id, node_id)`（待补）；若后端未补该命令则先只建笔记并提示暂未绑定。
  - 已有绑定笔记：直接打开 `/notes/:id`。
- 编辑器：Tiptap（`@tiptap/vue-3` + StarterKit），正文以 JSON 字符串存（`JSON.stringify(editor.getJSON())`）；`load_note({ id, name })` 读出后用 `editor.commands.setContent(parsed)`；不使用 Markdown。编辑器顶部工具栏：加粗、斜体、标题、列表、引用、代码块，快捷键沿用 Tiptap。
- 自动保存：监听 `onUpdate`，800ms 防抖调 `save_note({ id, name, content })`；顶栏显示 `已保存/保存中…/未保存`；切换笔记、失焦、关闭窗口前强制 flush。保存失败 toast 并保留未保存标记。
- 标题重命名：改名称后下次保存一起写回（`save_note` 的 name 字段）。
- 插件节点编辑等插件阶段再接入，本轮笔记编辑器不处理 `PluginNode`。

### 4.6 搜索页 `/search`

- 全局搜索框一次查两类：`search_nodes({ keyword })` 与 `search_notes({ name })`，分组展示，回车跳转；`Ctrl/⌘+K` 从任意页面聚焦。

### 4.7 设置页 `/settings`

- 笔记根目录：显示当前路径（`set_note_root` 设置），用 dialog 选目录；未设置时提示先设置。
- 外观：主题（浅色/深色/跟随系统）、正文字体（衬线/无衬线）、阅读字号（14–20）。
- 关于：版本（来自 `@tauri-apps/api/app` 或写死 0.1.0）、数据目录说明。
- 设置持久化：主题/字号/字体放 `localStorage`；笔记根目录以后端 `NoteRoot` 状态为准（重启后目前不会保留，后端后续持久化）。

---

## 5. 前端与 Rust 联动

### 5.1 调用链

`views/components` → `stores`（状态与缓存）→ `api/*.ts`（唯一 `invoke` 出口，薄封装）→ Tauri command → `services` → SQLite/文件。错误统一是 Rust 返回的中文字符串，在 view/store 的 `try/catch` 里转成 `ElMessage.error` 或页面错误态。不把 `invoke` 散落在组件中，不在 api 层吞错或改字段。

### 5.2 命令契约清单

现有命令（`commands/register.rs` 已注册，本轮前端直接对接）：

| 前端 api 函数 | 命令 | 入参 | 返回 | 用途 |
| --- | --- | --- | --- | --- |
| `nodeApi.searchNodes` | `search_nodes` | `{ q: NodeQuery }` | `Node[]` | 列表/搜索 |
| `nodeApi.uploadNode` | `upload_node` | `{ q: CreateNodeQuery }` | `ScanResult` | 扫描导入 |
| `storeHouseApi.searchStoreHouse` | `search_store_house` | `{ q: StoreHouseQuery }` | `StoreHouse[]` | 仓库下拉 |
| `tagApi.insertTag` | `insert_tag` | `{ tag: Tag }` | `number` | 新建标签 |
| `tagApi.searchTags` | `search_tags` | `{ q: TagQuery }` | `Tag[]` | 标签搜索/候选 |
| `identityTagApi.getTagsOfIdentity` | `get_tags` | `{ q: IdentityTagQuery }` | `Tag[]` | 实体的标签 |
| `identityTagApi.getIdentitiesOfTag` | `get_identity` | `{ q: IdentityQuery }` | `{ node: Node[], note: Note[] }` | 标签反查 |
| `identityTagApi.updateForIdentity` | `update_for_identity` | `{ q: UpdateIdentityTags }` | `void` | 给实体增删标签 |
| `identityTagApi.updateForTag` | `update_for_tag` | `{ q: UpdateTagIdentities }` | `void` | 标签页批量增删 |
| `noteApi.searchNotes` | `search_notes` | `{ q: NoteQuery }` | `Note[]` | 笔记列表 |
| `noteApi.insertNote` | `insert` | `{ q: InsertNoteQuery }` | `number` | 新建笔记 |
| `noteApi.loadNote` | `load_note` | `{ q: FileQuery }` | `NoteData` | 读正文 |
| `noteApi.saveNote` | `save_note` | `{ note: NoteData }` | `void` | 保存正文 |
| `systemApi.setNoteRoot` | `set_note_root` | `{ path: string }` | `string` | 设置笔记根 |
| `systemApi.openPath` | （前端 `@tauri-apps/plugin-opener`） | 路径 | — | 打开原文件 |

待后端按 `docs/backend-plan.md` 补齐后前端再接的命令（前端先写好 api 包装并标注 `TODO backend`，UI 做特性探测或禁用入口，不阻塞本轮运行）：

| 命令 | 用途 | 对应页面 |
| --- | --- | --- |
| `bind_note_to_node(note_id, node_id)` / `unbind_note(note_id)` | 一书一笔记绑定/解绑 | 笔记工作区 |
| `note_of_node(node_id)` | node 详情显示绑定笔记 | 书库详情 |
| `delete_node(id)` / `delete_note(id)` / `delete_tag(id)` | 删除操作 | 书库/笔记/标签 |

### 5.3 类型同步

按后端实际 serde 修正 `src/types/entity.ts` 等：新增 `Note`、`IdentityQuery`、`IdentityTagQuery`、`UpdateIdentityTags`、`UpdateTagIdentities`、`NoteQuery`、`InsertNoteQuery`、`NoteData`、`FileQuery`；`Node.store_house_id` 改 `number | null`；`StoreHouse.create_time` 修正拼写；删除 `NodeTagQuery` 旧类型和 `api/node_tag.ts`。字段保持 `snake_case`。

### 5.4 Pinia store 划分

- `useUiStore`：主题、字号、字体、侧栏折叠状态。
- `useLibraryStore`：仓库列表、当前仓库、节点列表/分页/关键字、选中 node、加载/错误态。
- `useTagStore`：标签列表与搜索缓存、按 identity 的标签缓存、增删标签的乐观更新与回滚。
- `useNoteStore`：当前笔记、脏标记、保存状态、防抖保存逻辑（或放 `useAutoSave` composable）。

---

## 6. 交互细节与验收标准

| 场景 | 交互规范 |
| --- | --- |
| 加载 | 列表用 Element Plus 骨架屏；超过 300ms 才显示加载态避免闪烁；错误显示重试按钮 + 后端中文错误 |
| 空状态 | 每个列表有图标 + 一句说明 + 主动作按钮（如"还没有书籍，去扫描导入"） |
| 表单校验 | 导入名称/路径非空、至少一个文件类型；非法时按钮禁用并就地提示 |
| 删除/破坏性操作 | 二次确认弹窗，确认按钮用 `--danger`；操作期间按钮 loading 防重复提交 |
| 保存 | 自动保存 800ms 防抖；顶部常驻状态文字；离开页面/切换笔记前 flush；失败保留本地内容 |
| 标签 | 回车提交、点击 × 移除、失焦关闭候选、最多 20 条候选；重复标签不新增 |
| 提示 | 成功/失败统一 `ElMessage`（3s 自动消失）；错误信息直接展示 Rust 返回文本 |
| 键盘 | `Ctrl/⌘+K` 搜索、`Ctrl/⌘+S` 立即保存笔记、`Esc` 关闭弹窗/取消聚焦；按钮和输入框有 `:focus-visible` 焦点环（`--primary`） |
| 窗口缩放 | 三个断点不出现横向滚动条；文本长路径/长标题用省略号 + title 提示 |

验收：`pnpm build`（vue-tsc + vite）零错误；`pnpm tauri dev` 在 Linux 桌面可启动；依次完成"扫描导入 → 列表 → 打开文件 → 打/删标签 → 按标签查 → 新建/编辑/保存笔记 → 设置根目录与主题"全流程；窗口宽度 860 / 1024 / 1440 三档布局正常。

---

## 7. 实施顺序

1. **P0 壳与清理**：加依赖与 Tauri dialog 插件；`main.ts` 挂载 router/pinia/Element Plus；`tokens.css`/`base.css` + 主题切换；搭 `AppShell` 与路由占位；删旧测试页、`config/route.ts`、`api/node_tag.ts`、旧 `types` 字段；同步 api/types。
2. **P1 书库与标签**：`useLibraryStore`/`useTagStore`；书库列表、仓库筛选、搜索、扫描导入弹窗、详情面板、`TagInput`、标签页、全局搜索页。
3. **P2 笔记**：Tiptap 编辑器封装、自动保存 composable、笔记列表与工作区、从 node 详情进入（绑定命令待后端补齐后接入）、设置页（根目录/主题/字号）。
4. **P3 打磨**：断点适配、快捷键、空/错/加载态、可访问性焦点、动效降级；按第 6 节验收。

---

## 8. 运行方式

```bash
# 1. 前端依赖（在项目根目录）
pnpm add vue-router@^4 pinia@^3 element-plus@^2 @element-plus/icons-vue@^2 @tauri-apps/plugin-dialog@^2

# 2. Rust 侧 dialog 插件（src-tauri）
cd src-tauri
cargo add tauri-plugin-dialog@2
# 并在 lib.rs 注册插件、capabilities/default.json 加 "dialog:default"

# 3. 开发运行
pnpm tauri dev

# 4. 类型检查 + 构建
pnpm build
pnpm tauri build
```

三端说明：代码与依赖均为纯 Web + Tauri 官方插件，无平台专属逻辑；Linux 需要系统 WebKitGTK（Tauri 常规依赖），macOS/Windows 用系统 WebView。图标、字体、滚动条、快捷键修饰键均已按三端差异处理。
