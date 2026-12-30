# 笔记编辑器方案：Markdown、Tiptap JSON 与插件标签

本文记录笔记编辑界面的重构思路与实现约定。目标是在保留 Tiptap JSON 存储格式的前提下，用 Markdown 语法编辑笔记，实时渲染完整 Markdown 与 WASM 插件标签，并把插件独立 UI 移到左侧导航“笔记”下方的独立按钮与独立页面。

## 1. 总体思路

- **存储不变**：笔记正文仍保存为 Tiptap JSON 字符串（`JSON.stringify(editor.getJSON())`），已有 JSON 笔记直接加载。
- **编辑体验使用 Markdown**：编辑器基于 Tiptap，接入 `@tiptap/markdown`、Table/TaskList/Image 扩展，支持常见 Markdown/GFM 语法与输入规则；不做左右分栏预览。
- **提供双向转换**：`src/markdown/converter.ts` 暴露 `markdownToTiptapJson` 与 `tiptapJsonToMarkdown`，既服务历史内容兼容，也供工具栏“复制 Markdown”和测试使用。
- **插件标签是独立块节点**：识别出的插件标签转换为 Tiptap 自定义块节点 `pluginTag`，而不是把插件 HTML 混入 Markdown 文本。
- **渲染隔离**：每个插件标签有独立 NodeView 与 Shadow DOM，HTML 经 DOMPurify 清洗，CSS 以 `textContent` 放入 Shadow DOM 的 `<style>`。
- **左侧插件按钮**：`manifest.ui = true` 且开启“侧边栏显示”的插件在左侧主导航“笔记”下方生成独立按钮；点击按钮跳转到独立的插件 UI 页面，以 iframe 展示，与笔记编辑界面无关；笔记编辑页不再嵌入右侧插件栏，也不保留底部按钮和弹窗。

## 2. 存储与 Markdown 转换

### 2.1 依赖

- `@tiptap/markdown`：基于 `marked` 的 Markdown 解析与序列化，提供与 Tiptap 扩展一致的 schema 映射。
- `@tiptap/extension-image`、`@tiptap/extension-table`、`@tiptap/extension-task-list`、`@tiptap/extension-task-item`：补齐 GFM 图片、表格、任务列表节点。
- 已有 `@tiptap/starter-kit` 提供标题、粗体/斜体/删除线、行内代码/代码块、引用、列表、链接、分割线等。

### 2.2 转换规则

- `src/markdown/extensions.ts` 的 `createNoteExtensions` 是编辑器与转换层共用的扩展配置，保证二者 schema 一致。
- `src/markdown/converter.ts` 使用 `MarkdownManager` 做 Markdown ↔ Tiptap JSON 转换。
- 加载笔记时：
  - 能解析为 Tiptap JSON 文档对象（含 `type` 字段）时直接作为内容加载；
  - 旧纯文本/旧 Markdown 内容用 `markdownToTiptapJson` 转换，并兼容 CRLF；
  - 转换后的 JSON 在后续自动保存时写回。
- 插件标签在 Markdown 解析前先由纯函数扫描器识别，转换成占位段落，解析后再替换为 `pluginTag` 节点；因此标签内容不会被 Markdown 语法破坏。
- `tiptapJsonToMarkdown` 序列化时，`pluginTag` 节点会恢复为原始标签语法 `<kind/>` 或 `<kind>content</kind>`；节点上的实例选择属性（`index`）只保存在 Tiptap JSON 中，不写入 Markdown，重新从 Markdown 解析后回到默认实例。
- 空 Markdown 会被规范化为包含一个空段落的标准文档，避免生成不合法的 Tiptap 文档。

## 3. 插件标签语法与识别

标签语法以 `docs/plugin.md` 为准：

- `kind_close = true`：`<kind/>`，调用无参 `handle()`；
- `kind_close = false`：`<kind>内容</kind>`，调用 `handle("内容")`；
- 语法与 manifest 的 `kind_close` 不匹配的文本不识别为插件标签；
- 仅识别插件列表（`list_plugins` / `refresh_plugins`）中出现过的 `kind`，插件列表刷新/导入后编辑器自动更新识别规则并重新扫描文档；
- 围栏代码块、缩进代码块、行内代码中的标签保持普通文本，不渲染。

模块 `src/plugins/tagSyntax.ts` 提供纯函数：

- `normalizePluginKindSpecs` / `findPluginTagsInText`：文本级标签扫描；
- `findMarkdownPluginTags`：Markdown 级扫描，自动跳过代码块与行内代码；
- `formatPluginTagSource` / `parsePluginTagSource`：标签源码格式化与解析。

编辑器内的实时识别由 `src/editor_extensions/PluginTag.ts` 的 ProseMirror 插件完成：输入使文档变化后，扫描顶层段落中不带行内代码标记的文本，将完整标签替换为 `pluginTag` 块节点，并保留标签前后的文本为独立段落。代码块和带 `code` mark 的文本不参与转换。

## 4. 插件标签块与渲染

`pluginTag` 节点是 `block`、`atom`、`selectable` 节点，attrs 包括：

| 属性 | 说明 |
| --- | --- |
| `kind` | 插件 kind |
| `content` | `kind_close=false` 时的标签内容 |
| `kindClose` | 与 manifest 一致的标签形态 |
| `index` | 选中的插件实例编号；`null` 表示默认取编号最小的有效实例 |
| `rawSource` | 源码未落入已安装插件的 WASM 标签范围时保存原文；`null` 表示正常标签源码 |
| `viewMode` | 标签块显示模式：`split`（左右分栏）、`source`（仅源码）、`render`（仅渲染） |

每个标签由 `src/editor_extensions/PluginTagView.vue` 渲染为独立块状界面，支持三种显示模式，顶部操作栏提供“左右 / 源码 / 渲染”切换按钮：

- **左右模式**：源码区与渲染区左右等分；
- **源码模式**：只显示可编辑的源码区，不渲染；
- **渲染模式**：只显示渲染结果（未识别源码显示原文）。
- 顶部操作栏同时显示插件名称、kind、当前实例编号，以及“重新渲染”“删除”按钮；
- **左侧源码区**是可直接编辑的 `textarea`，展示并可修改完整标签源码（如 `<hello_wasm/>` 或 `<echo_wasm>内容</echo_wasm>`）；编辑输入期间只更新本地草稿，不提交节点属性、不调用 WASM、不渲染；输入框失焦（移出当前框）后才解析并提交节点属性（`kind` / `content` / `kindClose`，切换 kind 时重置实例编号），随后重新渲染；
- 失焦时若源码不在当前已安装插件的 WASM 标签范围内（语法不匹配 `kind_close`、kind 未安装或只是普通文本），不删除内容、不弹出错误，而是把原文写入 `rawSource` 并在渲染区按原文显示，导出 Markdown 也保留原文；之后重新编辑为有效标签即可恢复渲染；
- **右侧渲染区**编辑期间显示“编辑中”提示，不展示旧结果；失焦后渲染最新有效源码，WASM 调用做防抖；`kind_close=false` 的标签内容直接在源码区修改，无需单独的输入框；
- 同一 kind 存在多个有效实例时显示选择器，按编号升序排列，默认渲染排序最前的有效实例，后面的实例不渲染；切换后立即重新调用对应实例并保存选择；
- 调用失败、超时或插件损坏时在右侧渲染区显示中文错误与重试入口。

渲染流程（`src/plugins/renderPlugin.ts`）：

1. 通过 `dispatch_dynamic_tag` 获取 `{ html, css }`；
2. 每次调用创建/复用自己 NodeView 的 Shadow Root；
3. `css` 以 `textContent` 放入 Shadow DOM 的 `<style>`；
4. `html` 经 DOMPurify 清洗后写入 Shadow DOM 内 `.plugin-content`；
5. 使用请求序号防止旧请求覆盖新结果，组件卸载时清理定时器与 Shadow 内容；
6. 编辑源码期间与仅源码模式不发起渲染；失焦提交后或切回左右/渲染模式时再渲染。

## 5. 侧边栏插件 UI

- 插件管理页 `src/views/PluginsView.vue` 将 `ui=true` 插件的开关文案保持为“侧边栏显示”，说明为在左侧导航“笔记”下方显示按钮；
- 开关状态仍以 `{ index, kind }` 持久化在 `localStorage` 的 `amber.pluginNoteUi`（Pinia `stores/plugin.ts` 的 `noteUiPlugins` 只返回仍存在、有效且开启 UI 的实例）；
- 左侧主导航 `src/layouts/SidebarNav.vue` 在“笔记”项下方渲染已开启插件的独立按钮（`noteUiPlugins`），与“书库”“标签”“搜索”“笔记”等主导航项同级对齐、同一缩进与行高，不嵌套子列表缩进；按钮显示插件名称与编号提示，侧栏收起时仅显示图标；
- 点击按钮跳转到独立路由 `/plugin-ui/:kind/:index`，由 `src/views/PluginUiView.vue` 在应用主内容区展示插件 UI；该页面与笔记编辑界面完全无关；
- 每个插件 UI 通过 `get_plugin_ui_url(kind, index)` 获取地址，在独立 `iframe` 中加载 `ui/index.html`，页面独立维护加载/错误/重载状态；
- iframe 使用 `sandbox="allow-scripts allow-same-origin allow-forms allow-modals"`，不向父页面或笔记编辑器暴露通信接口，也不监听 `postMessage`；
- 原笔记编辑页右侧插件栏、笔记底部“插件 UI”按钮栏、弹窗及相关组件全部移除。

## 6. 模块结构

```
src/
├─ markdown/
│  ├─ extensions.ts        # 编辑器与转换层共用的 Tiptap 扩展配置
│  └─ converter.ts         # Markdown ↔ Tiptap JSON 转换
├─ plugins/
│  ├─ tagSyntax.ts         # 标签语法纯函数扫描/格式化
│  ├─ pluginRegistry.ts    # 插件实例排序、kind 规则与默认实例
│  └─ renderPlugin.ts      # DOMPurify + Shadow DOM 渲染
├─ editor_extensions/
│  ├─ PluginTag.ts         # pluginTag Tiptap 节点与实时识别插件
│  └─ PluginTagView.vue    # 标签块 NodeView（实例选择、防抖调用、错误提示）
├─ components/note/
│  └─ NoteEditor.vue       # 编辑器入口、Markdown 加载/保存、复制 Markdown
├─ layouts/SidebarNav.vue  # 左侧主导航与“笔记”下方插件 UI 按钮
├─ views/PluginUiView.vue  # 独立插件 UI 页面（iframe）
└─ stores/plugin.ts        # 插件列表、侧边栏开关与本地持久化
```

## 7. 测试与验证

前端使用 Vitest（Node 环境运行转换/语法测试，jsdom 环境运行 Shadow DOM/清洗测试），`jsdom` 为测试依赖：

```bash
pnpm test
pnpm build
```

测试文件：

- `src/plugins/tagSyntax.test.ts`：标签语法、kind_close 匹配、嵌套、源码解析、代码块/行内代码忽略；
- `src/markdown/converter.test.ts`：常见 Markdown/GFM 解析、插件标签块转换、代码中标签保留、Markdown 序列化与往返、旧内容兼容；
- `src/plugins/pluginRegistry.test.ts`：同 kind 多实例排序、默认取最小有效编号、损坏实例规则；
- `src/plugins/renderPlugin.test.ts`：DOMPurify 清洗、Shadow DOM 样式写入、防脚本注入、重复渲染替换；
- 标签源码编辑、语法校验与解析复用 `src/plugins/tagSyntax.ts` 的 `parsePluginTagSource`，由 `tagSyntax.test.ts` 覆盖 `<kind/>` 与 `<kind>content</kind>` 的源码编辑和错误语法拒绝。

后端仍按 `docs/plugin.md` 执行 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo check`、`cargo test` 与 `cargo check --no-default-features`。

## 8. 边界与后续

- 插件标签块提供左右分栏、仅源码、仅渲染三种模式；源码编辑期间不渲染，失焦后渲染，未识别源码按原文显示；笔记正文不做整篇左右分栏。
- 同 kind 多实例选择保存在 Tiptap JSON 中；Markdown 导出/导入默认回到排序最前的有效实例。
- 行内代码跨行等极端 Markdown 场景的标签忽略按常见语法处理；正文动态标签中的图片及相对资源解析不在本期范围。
- 旧笔记若为非 JSON 的 Markdown/纯文本，会在加载时转换并在下次保存时按 Tiptap JSON 写回。
