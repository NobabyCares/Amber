# 插件系统需求与后端契约

本文档定义 `read_note` 的 WASM 插件方案。后端实现位于 `src-tauri/src/plugins/`；前端已接入侧边栏“插件”管理页、导入/刷新/备份、插件 UI 开关、笔记编辑器动态标签渲染，以及左侧导航“笔记”下方的独立插件 UI 按钮与独立 UI 页面（详见 `docs/note-editor.md`）。旧版平铺插件、旧 manifest（`entry` 字段等）、`plugin_db`/数据库与 CodeMirror 插件扩展能力全部废弃，不做兼容。

## 1. 总体目标

- 用户通过 zip 包导入插件；后端解压、校验并安装到编号目录。
- 插件由 WASM 组件实现，提供成对标签的渲染函数 `handle`；后端调用后返回 `{ html, css }`。
- 插件可带独立 UI，以 iframe 加载，资源通过自定义协议 `plugin-ui` 提供。
- 插件目录在应用启动时扫描；WASM 懒加载编译并按需缓存，导入和手动刷新时强制编译校验。
- 支持手动备份整个 `plugins` 目录（只备份，不做恢复）。
- 插件运行在受限 WASM 沙箱中，仅能读写自己的插件目录，不能访问宿主文件系统其他位置或网络。

## 2. 目录结构

插件根目录：`<app_data_dir>/plugins/`（当前平台示例：Linux `~/.local/share/com.tiny.read_note/plugins`）。

```
plugins/
├─ <编号>/
│  └─ <kind>/
│     ├─ manifest.json
│     ├─ <kind>.wasm
│     ├─ style.css            # 可选；缺失时首次读取/调用自动创建空文件
│     └─ ui/                  # 可选，仅 ui=true 时使用
│        ├─ index.html        # 默认入口（存在时必须位于 ui/ 内）
│        └─ ...               # 相对资源以 ui/ 为根
└─ .import-* / .plugins-backup-*  # 临时目录/文件，扫描与备份时跳过
```

- 编号目录名必须是规范十进制正整数：`1`、`2`…，不允许 `0`、前导零（`01`）、负数或非数字。
- 启动扫描只遍历编号目录：`<编号>/<kind>/` 下读取 `manifest.json` 并检查必要文件；临时目录、符号链接目录、非法编号目录被忽略。
- 多插件实例通过 `<编号>/<kind>` 区分。同一 `kind` 再次导入时替换已有同 `kind` 的实例并保留最小编号；不同 `kind` 分配当前最大编号 + 1。
- 调用/读取样式/打开 UI 时：
  - 显式传 `index` 则只使用该编号下匹配 `kind` 的实例；
  - 不传 `index` 则默认选择该 `kind` 下**编号最小的有效实例**。
- 目录/manifest 缺失或损坏、必要 WASM 缺失或为符号链接等，在列表/刷新结果中标记为无效（`valid: false`，`error` 为中文原因）。刷新会重新扫描并编译校验所有 WASM；失败实例标记损坏并清出组件缓存。

## 3. manifest.json

严格使用以下字段：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | string | 必填，非空 |
| `name` | string | 必填，非空 |
| `version` | string | 必填，非空 |
| `author` | string? | 可选 |
| `description` | string? | 可选 |
| `kind` | string | 必填；同时作为目录名和 `<kind>.wasm` 文件名 |
| `ui` | bool | 必填；是否启用独立 UI |
| `kind_close` | bool | 必填；true 为成对标签关闭端，false 为需要标签内容 |

规则：

- 未列出的多余字段忽略，不导致失败。
- `kind` 必须非空、最长 64 字节，只允许 ASCII 字母、数字、`_`、`-`；拒绝路径分隔符、`.`、空格、非 ASCII、Windows 保留设备名（`CON`、`PRN`、`AUX`、`NUL`、`COM1`…`LPT9`，大小写不敏感）。
- `manifest.json` 必须是普通文件、非符号链接，体积不超过 64 KiB。
- 插件根目录名必须等于 `manifest.kind`。
- WASM 文件名必须等于 `<kind>.wasm`，且与 `manifest.json` 同层；缺失、非普通文件、符号链接或超过 100 MiB 均判无效/损坏。

## 4. WASM 组件契约

WIT 包名、接口名、world 名固定，`package` 不加版本号：

```wit
package hello:wasm;

interface api {
    // kind_close = true 时：
    handle: func() -> string;
    // kind_close = false 时：
    // handle: func(input: string) -> string;
}

world plugin {
    export api;
}
```

- 组件必须导出接口 `hello:wasm/api`，该接口实例下必须导出函数 `handle`。
- `kind_close = true`：`handle() -> string`。传入标签内容被忽略。
- `kind_close = false`：`handle(input: string) -> string`；输入为 `<kind>xxxx</kind>` 中的 `xxxx` 原文（未转义、不做 trim），缺失内容时为空串。
- `handle` 返回 HTML 片段（不是完整文档、不包含 `<style>`）。后端不拼接 HTML/CSS，返回独立对象：
  ```json
  { "html": "<div>...</div>", "css": "..." }
  ```
- 导入与刷新阶段必须编译 WASM，并校验导出接口、`handle` 参数与返回类型签名；不匹配直接失败/标记损坏。
- 启动扫描不编译 WASM；首次调用时懒编译并缓存。插件自己修改自身目录（含 WASM 文件）后，可通过手动刷新重新校验；刷新失败标记损坏。
- `style.css` 可缺省，读取样式或调用插件时若缺失则创建空文件；每次读取最新内容，不缓存。

### 4.1 前端渲染约定

- `dispatch_dynamic_tag` 返回 `{ html, css }` 对象，API 层类型为 `DispatchResult`；前端不得把所有内容拼成单一字符串。
- 正文动态标签由 Tiptap 自定义块节点 `pluginTag` 渲染：每个标签使用独立 NodeView 与独立 Shadow DOM，`html` 先经 DOMPurify 清洗后再写入，`css` 通过 `textContent` 放入 Shadow DOM 的 `<style>`，不使用 `innerHTML`。输入变化做防抖后再调用 `dispatch_dynamic_tag`，调用失败或后端超时在标签位置显示错误并可重试。
- 标签只识别插件列表（`list_plugins` / `refresh_plugins`）中存在的 kind，并遵循 `kind_close` 语法；代码块和行内代码中的标签不渲染。
- 同一 `kind` 有多个有效实例时按编号升序选择，默认渲染编号最小的有效实例，其余实例不渲染；标签外层提供实例选择器，切换后重新渲染并保存到 Tiptap JSON 节点属性中（导出 Markdown 时不写入标签语法）。
- 动态标签 NodeView 提供三种模式：左右分栏、仅源码、仅渲染。源码区可直接编辑完整标签源码（含 `<kind/>`）；编辑输入期间不提交属性也不渲染，失焦后再解析并渲染；若源码不在已安装插件的 WASM 标签范围内，则保留原文并在渲染区按原文展示。
- 独立 UI 层通过左侧导航“笔记”下方的插件按钮（与“笔记”“标签”等主导航项同级对齐）进入独立页面，以 iframe 加载；与笔记编辑器无关，iframe 沙箱不与笔记内容通信；图片及相对资源在正文动态标签中暂不处理。

## 5. 沙箱与资源限制

- 每次 `handle` 调用创建独立 `Store` 与 WASI 上下文，互不共享实例状态。
- WASI 仅 preopen 该插件自己的 `<编号>/<kind>/` 目录，映射为 `.`，授予读写改权限；不继承参数/环境变量。
- 默认关闭 TCP/UDP/DNS 等网络能力；不能访问宿主/父目录或其他插件目录。
- 默认单次调用超时 **5 秒**（可通过 `PluginConfig::call_timeout` 调整，后续可作为设置项暴露）。超时通过 Wasmtime epoch interruption 触发并辅以异步超时兜底，返回中文超时错误。
- 默认线性内存上限 64 MiB，表/实例/内存数量也有上限；输入字节上限 10 MiB（仅 `kind_close=false`），输出 HTML 字节上限 2 MiB，`style.css` 上限 1 MiB。

## 6. 导入 zip 与安全校验

导入流程：用户选择 zip → 后端安全解压到 `plugins/.import-*` 临时目录 → 读取 manifest、编译并校验 WASM 导出与签名 → 确定编号 → 原子替换/移动到 `plugins/<编号>/<kind>/`。

- 支持平铺 zip 或套一层/多层目录：找到**唯一**的 `manifest.json` 所在层作为插件根，只复制该层内容到插件目录；只复制 `manifest.json`、同层 `<kind>.wasm`、`style.css`、`ui/` 及其他该层合法文件，忽略插件根之外的条目。
- 同 `kind` 再次导入 = 替换旧目录并保留原有编号；替换前旧目录先移入临时暂存区，新目录 rename 成功后才清理；失败时尝试回滚。旧导入失败不产生编号目录、不影响现有插件。
- 自行校验 zip 安全：
  - 拒绝绝对路径（`/` 开头、盘符）、反斜杠 `\`、冒号 `:`、NUL；
  - 拒绝 `.` / `..` / 空路径段 / 以点或空格结尾的段、Windows 保留名；
  - 拒绝符号链接和特殊文件；拒绝重复文件路径；
  - 限制 zip 文件体积 100 MiB、条目数 2000、单文件解压 100 MiB、总解压 200 MiB；同时校验中央目录声明大小与实际解压流式字节数，防解压炸弹；
  - 所有解压目标路径必须位于暂存目录内。
- zip 损坏、`manifest.json` 缺失/多个、缺少 `<kind>.wasm`、WASM 编译/签名失败等均返回中文错误。

## 7. 独立 UI 与 `plugin-ui` 协议

- `manifest.ui = true` 时允许通过 `get_plugin_ui_url` 获取 iframe 地址；导入/刷新不强制要求 `ui/index.html` 存在，但打开 UI 时缺失入口必须返回中文错误。
- `manifest.ui = false` 时忽略 `ui/` 目录内容，调用 `get_plugin_ui_url` 返回“未启用 UI”错误。
- 入口默认 `ui/index.html`；页面内相对资源基于 `<scheme>://.../plugins/<编号>/<kind>/ui/` 解析。
- URL 仅由后端生成：

  ```
  macOS / Linux: plugin-ui://localhost/plugins/<编号>/<kind>/ui/index.html
  Windows:       http://plugin-ui.localhost/plugins/<编号>/<kind>/ui/index.html
  ```

- 协议 handler 只接受 `/plugins/<编号>/<kind>/ui/<文件>` 形式：
  - 校验编号为规范正整数、kind 合法；
  - URL 解码后拒绝反斜杠、NUL、冒号、空段、`.`、`..`；
  - 插件根目录、`ui` 目录、目标文件均 canonicalize，并确认 `ui/` 位于插件根内、目标文件位于 `ui/` 内，阻断符号链接逃逸；
  - 目标必须是普通文件；响应禁用缓存。

## 8. 手动备份

- `backup_plugins(target_path)` 把整个 `plugins` 目录打成 zip，写到前端选择的保存路径（文件选择由前端 `tauri-plugin-dialog` 完成）。
- 归档内条目使用 `plugins/<编号>/<kind>/...` 前缀，便于整体解压还原；仅备份，不提供恢复命令。
- 跳过 `plugins` 下的 `.import-*` 临时目录、`.plugins-backup-*` 临时文件及所有符号链接/特殊文件。
- 先写入目标同目录临时文件并落盘，再原子替换目标文件。
- 目标路径不能位于 `plugins` 目录内部，不能是目录；父目录不存在时自动创建。返回实际保存路径。

## 9. 后端命令与数据结构

插件模块受 Cargo feature `plugins` 门控；当前 `default = ["plugins"]`，可用 `--no-default-features` 做最小构建。错误统一为中文 `String` 返回前端。

| 命令 | 入参 | 返回 | 说明 |
| --- | --- | --- | --- |
| `list_plugins` | 无 | `PluginInfo[]` | 返回最近一次扫描/刷新/导入后的缓存列表，不触发磁盘重扫 |
| `refresh_plugins` | 无 | `PluginInfo[]` | 重扫目录与 manifest，并编译校验全部 WASM；失败标记损坏 |
| `import_plugin` | `zip_path: string` | `PluginInfo` | 导入 zip，校验签名后安装；同 kind 保留编号替换 |
| `dispatch_dynamic_tag` | `args: PluginArgs` | `{ html, css }` | 选择实例、懒编译/调用 `handle`、读取/创建最新样式 |
| `get_plugin_style` | `args: PluginArgs` | `string` | 读取指定插件最新 `style.css`；缺失则创建空文件 |
| `get_plugin_ui_url` | `kind: string, index?: number` | `string` | 校验 `ui` 开关与入口文件后返回 iframe 地址 |
| `backup_plugins` | `target_path: string` | `string` | 备份整个 `plugins` 目录到指定 zip 路径 |
| `get_webview2_status` | 无 | `WebView2Status` | Windows WebView2 版本与可用性，其他平台返回 `n/a` |

数据结构：

```ts
interface PluginArgs {
  index?: number       // 不传时选该 kind 编号最小的有效实例
  kind: string
  content?: string     // kind_close=false 时传给 handle 的标签内容，默认 ""
}

interface DispatchResult {
  html: string
  css: string
}

interface PluginManifest {
  id: string
  name: string
  version: string
  author?: string | null
  description?: string | null
  kind: string
  ui: boolean
  kind_close: boolean
}

interface PluginInfo {
  index: number
  kind: string
  manifest: PluginManifest | null
  valid: boolean
  error: string | null
}

interface WebView2Status {
  version: string
  sufficient: boolean
}
```

## 10. 代码模块

```
src-tauri/src/plugins/
├─ mod.rs          模块导出
├─ error.rs        中文插件错误类型
├─ types.rs        PluginArgs / DispatchResult / PluginInfo / PluginConfig
├─ manifest.rs     manifest 解析校验、WASM 文件检查
├─ scan.rs         编号目录与插件目录扫描、损坏标记
├─ wasm_host.rs    Wasmtime 引擎、epoch 超时、WASI 沙箱、签名校验与调用
├─ zip_import.rs   安全解压、编号分配、原子替换安装
├─ backup.rs       插件目录备份为 zip
├─ manager.rs      生命周期、缓存、选择与对外 API
└─ tests.rs        模块测试（含真实 fixture WASM）
```

相关入口与工具：

- `src-tauri/src/commands/plugin.rs`：Tauri 命令适配层（薄，重活放 `spawn_blocking` 或异步任务）。
- `src-tauri/src/init/plugins.rs`：启动创建 `PluginManager` 并执行初始扫描（不编译 WASM）。
- `src-tauri/src/utils/plugin_path.rs`：`kind` 与编号目录名校验。
- `src-tauri/src/utils/plugin_ui_protocol.rs`：`plugin-ui` 协议与路径越界防护。
- `src-tauri/src/commands/register.rs`：在 `plugins` feature 下集中注册插件命令。

## 11. 前端接入

- 侧边栏“设置”下方新增“插件”入口（路由 `/plugins`），`src/views/PluginsView.vue` 展示插件实例列表、有效/损坏状态、错误信息与 WebView2 提示。
- 插件页支持选择 zip 导入（`import_plugin`）、手动刷新（`refresh_plugins`）、选择目标路径备份（`backup_plugins`）以及预览 `ui=true` 插件的独立 UI。
- 对有效且 `manifest.ui = true` 的插件实例提供“侧边栏显示”开关，选择结果按 `编号 + kind` 持久化在本地（`amber.pluginNoteUi`）。
- 开启后，左侧主导航“笔记”下方会出现该插件的独立按钮；点击按钮跳转到独立路由 `/plugin-ui/:kind/:index`，按需调用 `get_plugin_ui_url`，在独立页面的 iframe 中显示 `ui/index.html`，并支持重新加载、重试与中文错误提示。
- 插件 UI 与笔记编辑界面无关：笔记编辑页不嵌入右侧插件栏，也不再显示底部按钮或弹窗。
- 独立插件 UI 页面与笔记编辑器/插件标签渲染完全隔离，不通过 `postMessage` 或其他方式与笔记内容通信。
- 编辑器使用 Tiptap + Markdown 转换层，支持完整 Markdown 渲染和动态插件标签块；标签块支持左右分栏、仅源码、仅渲染三种模式，源码编辑期间不渲染，失焦后再渲染，未识别源码按原文显示。具体设计与模块见 `docs/note-editor.md`。
- 前端 API 与类型已切换到新的 `PluginInfo` / `PluginManifest` / `PluginArgs` / `DispatchResult`；旧 `plugin_db`、CodeMirror 插件注册表与旧插件节点组件已删除。

## 12. 测试与验证

`src-tauri/tests/fixtures/` 存放用于测试的真实 WASM 组件（由 `wasm32-wasip2` 目标构建）：

- `hello_wasm.wasm`：`() -> string`，验证调用、默认样式创建与动态读取；
- `echo_wasm.wasm`：`(string) -> string`，验证标签内容透传与空串；
- `loop_wasm.wasm`：死循环，验证 epoch 超时；
- `fs_wasm.wasm`：尝试写自身目录与越界路径，验证 WASI 权限隔离。

测试覆盖 manifest 校验、扫描/刷新损坏标记、编号分配与同 kind 替换、签名校验、超时、文件系统沙箱、zip 安全拒绝（路径穿越、绝对路径、反斜杠、符号链接、保留名、缺失/多个 manifest、WASM 名不符）、备份、UI URL 与协议路径/符号链接防护。

常用命令：

```bash
cd src-tauri
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo check
cargo test
cargo check --no-default-features
```
