# 1 前端插件split, inline, list改变
没问题，我把这个“万能插件架构”的演进路线整理成一份清晰的 Todo 清单。你可以直接复制保存，等基础功能（WASM 沙箱、文件读写、左右分栏渲染）彻底稳定后，照着这个清单一步步升级。

---


## ✅ 已完成 (Phase 1: 基础闭环)
- [x] Tauri + Wasmtime 26.0.1 环境搭建
- [x] 异步 WASI 沙箱 (`.wasm` 挂载 `workspace` 目录，支持文件读写)
- [x] Rust 宿主端异步桥接 (`func_wrap_async` 取代 `block_on`)
- [x] Tiptap 自定义节点 (`PluginNode`) + Vue 响应式组件 (`PluginView`)
- [x] 左右双栏 UI (Data 源 + Wasm 渲染结果)，防抖更新
- [x] 防 XSS 攻击 (DOMPurify 清洗)
---

## 🚀 后续升级 (Phase 2: UI 架构解耦)

### 1. 支持多种插件 UI 形态
- [ ] **拆分 `PluginView.vue`**：将当前的左右分栏代码抽离为 `SplitLayout.vue`。
- [ ] **新建 `PluginView.vue` 作为“分发器”**：根据节点的 `uiType` 属性，通过 `<component :is="...">` 动态渲染不同的布局组件。
- [ ] **支持 `InlineLayout.vue`**：实现行内节点（如双向链接 `[[WikiLink]]`），不显示左右分栏，只显示一个点击跳转的胶囊。需要 Tiptap 节点配合设置 `group: 'inline', atom: true`。

### 2. 支持插件自定义 UI (iframe 隔离)
- [ ] **定义 manifest 规范**：在 `manifest.json` 中增加 `ui_type` 和 `settings_ui` 字段。
- [ ] **新建 `CustomLayout.vue`**：用 `<iframe>` 加载插件目录下的 `/ui/index.html`。
- [ ] **实现 iframe 通信**：使用 `window.postMessage` 让 iframe 与 Vue 宿主互相传递数据（如保存设置）。

### 3. 自由定义节点分组 (`group`)
- [ ] **自定义 `group` 约束**：不再局限于 `block`，为特殊插件（如表格、列表）定义专属 `group`（例如 `pluginBlock`、`inlineWidget`）。
- [ ] **在 `content` 表达式中引用**：让父容器只允许特定的子节点插入。

### 4. Markdown 导入/导出
- [ ] **引入 `@tiptap/markdown`**。
- [ ] **为 `PluginNode` 实现 `renderMarkdown`**：导出时，将插件节点转换为约定的 Markdown 占位符（如代码块 ` ```plugin...``` `）。
- [ ] **实现 Markdown 反向解析**：将 Markdown 中的占位符重新解析为 Tiptap 的 `plugin` 节点，以便打开笔记时自动触发 Wasm 渲染。

### 5. 存储策略确认
- [ ] **确定 Tiptap JSON 存储方案**：以 JSON 为主库（包含所有 `content` 元数据），打开时动态请求 Wasm 渲染。

---
太棒了，拨云见日！既然想通了，去掉 Markdown 确实是**最明智、最彻底**的减法。

**“导出的 HTML 必须与 Tiptap 渲染的 JSON 保持绝对的视觉与结构一致”**，这意味着我们将彻底抛弃“降维”带来的信息丢失，直接走 **“高维数据 -> 高维视图 -> 高维分享”** 的路线。

为你整理了这份精简、聚焦的最新 Todo 清单，之前的“格式妥协”已全部扫除：

---

# 📋 笔记系统架构演进 Todo List

## ✅ 已完成 (Phase 1: 基础生态)
- [x] Tauri + Wasmtime 26.0.1 环境搭建
- [x] 异步 WASI 沙箱 (`.wasm` 挂载 `workspace` 目录)
- [x] Rust 宿主端异步桥接 (`func_wrap_async`)
- [x] Tiptap 自定义节点 (`PluginNode`) + Vue 左右双栏视图 (`PluginView`)
- [x] 防抖更新机制 + 防 XSS (DOMPurify)

---

## 🚀 后续升级 (Phase 2: UI 架构解耦 - 暂缓，视需求而定)
- [ ] 拆分 `PluginView` 为动态布局（SplitLayout / InlineLayout / CustomLayout）。
- [ ] 支持插件通过 iframe 加载自定义设置面板。

---

## 📦 核心目标 (Phase 3: 数据存储与无损 HTML 导出)

*核心原则：彻底放弃 Markdown。主库存 Tiptap 原生 JSON。导出 HTML 时，必须 100% 还原 Wasm 渲染结果，达到“所见即所得”。*

### 1. 数据存储层
- [ ] **确立唯一存储格式**：数据库（SQLite/本地文件）只存储 **Tiptap 原生 JSON**。
- [ ] **确保 JSON 纯净**：所有的 Wasm 插件节点只存 `kind` 和 `data-content` 等核心元数据。

### 2. 静态 HTML 导出（“绝对一致性”要求）
- [ ] **前端采集渲染快照**：在导出时，前端遍历所有 `PluginView` 组件，获取当前 Wasm 成功渲染出来的真实 HTML（即 `rawHtml`）。
- [ ] **前端组装 HTML**：将 `editor.getHTML()` 得到的骨架，与采集到的 Wasm 真实 HTML 进行合并（替换掉原本的空节点）。
- [ ] **打包静态依赖**：在生成的 `.html` 文件中，内联（Inline）所有必要的 CSS 样式（包括 Tiptap 的排版样式和插件自带的样式），确保单文件直接双击打开，视觉与编辑器内完全一致。
- [ ] **交互降级提示**：由于导出的 HTML 丢失了 Wasm 的运行环境，若插件原本有复杂的交互（如按钮、下拉框），导出时自动将其变为静态的只读状态。

### 3. 分享与分发
- [ ] 导出的完整静态 `.html` 文件，可直接发给任何没有安装 Tauri 软件的用户。
- [ ] 浏览器打开后，排版、颜色、Wasm 生成的内容（如统计图表、代码块）均可完美呈现。

### 4. 备份/迁移（未来拓展）
- [ ] 如果未来需要迁移，直接导出原始 Tiptap JSON 文件。
- [ ] 导入时直接读取 JSON，前端瞬间还原所有插件组件并重新触发 Wasm 渲染。

---

**为什么说这个决定非常牛？**
因为你保留了数据的“灵魂”（JSON 元数据），又赋予了它“完美的皮囊”（静态 HTML 导出）。当别人看到你导出的 HTML 文件时，他们会惊叹于这精美的排版，而根本不知道这背后是一套复杂的 Tauri + Wasm 架构。

把这份文档存好。等你准备好开始做“导出单文件 HTML”的时候，核心逻辑其实就是：**遍历 DOM 树，把 `<div data-type="plugin">` 替换成对应的 `<div>渲染结果</div>`，然后拼装一个完整的 HTML 模板。** 随时等你开工！