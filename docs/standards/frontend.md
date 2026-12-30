# 前端代码规范（Vue 3 / TypeScript / Tauri WebView）

适用范围：项目根目录下的 `src/`、`index.html`、`vite.config.ts`、`tsconfig*.json`。

## 1. 目录职责

```
src/
├─ api/                 所有后端调用的唯一出口（invoke 只允许出现在这里）
├─ types/               与 Rust serde 结构对应的 TS 类型（entity/query/mutation/response）
├─ view/                页面级组件（测试页、业务页）
├─ editor/              CodeMirror 相关逻辑
├─ editor_extensions/   Tiptap 节点与 NodeView 组件
├─ plugins/             插件注册表、widget、缓存等运行时工具
├─ config/              静态配置（如 route.ts）
├─ assets/              静态资源
├─ main.ts / App.vue    入口与壳
└─ vite-env.d.ts
```

- 新页面放 `src/view/`，新业务域逻辑放 `src/<domain>/`，不要再往 `view/` 里堆工具函数。
- `api/` 之外禁止直接 `import { invoke } from "@tauri-apps/api/core"`。
- 全局状态/路由等基础设施等实际引入时再建目录，不预建空壳。

## 2. 命名

| 对象 | 规则 | 示例 |
| --- | --- | --- |
| Vue 组件文件 | `PascalCase.vue` | `PluginView.vue`、`PluginSettingFrame.vue` |
| 其余 TS 文件 | `camelCase.ts` | `plugin_registry.ts`、`plugin_widget.ts` |
| 组件 `defineProps` 接口 | `PascalCase` | `interface Props { ... }` |
| 类型 / 接口 / 枚举 | `PascalCase` | `PluginManifest`、`DbRequest` |
| 函数 / 变量 / ref | `camelCase` 动词开头 | `loadAll`、`selectedNode`、`isWindows` |
| 常量 | `UPPER_SNAKE_CASE` | `SCHEMA`、`ALLOWED_TAGS` |
| 组合式函数 | `useXxx` | `usePluginRegistry` |
| CSS class | `kebab-case`，同一组件内可带块前缀 | `plugin-toolbar`、`pane-header` |
| emit 事件 | `kebab-case` 或现有多数风格 `kebab-case`，不复用原生事件名 | `close` |

- **后端字段保持 `snake_case`**：TS 类型字段（`store_house_id`、`create_time`）和后端 serde 输出一一对应，不做大小写转换。
- `invoke` 的命令名与 Rust `#[tauri::command]` 函数名完全一致；传参对象的 key 与 Rust 命令参数名一致（常见是 `q`、`tag`、`note_id` 等），不要在前端擅自改名。

## 3. TypeScript

- tsconfig 已开 `strict`、`noUnusedLocals`、`noUnusedParameters`；保持零报错（`pnpm build` 会跑 `vue-tsc --noEmit`）。
- 新代码禁止 `any`：确实未知先用 `unknown` 再收窄；现有 `PluginView.vue` 里的 `node: any` 在重构时替换为 Tiptap 的 `NodeViewProps` 等官方类型。
- 类型导入用 `import type { ... }`，与值导入分开，避免打包副作用。
- 优先字面量联合类型代替魔法字符串：`type ViewMode = "both" | "data" | "wasm"`。
- 禁用 `@ts-ignore`；确需忽略时写 `@ts-expect-error` 并附一行原因。
- 非空断言 `!` 只允许紧跟判空之后（如 `if (!el) return; el!` 不如局部变量收窄）；能用 `??` / `?.` 就不用断言。
- 公共类型集中在 `src/types/`，由 `src/types/index.ts` 统一导出；页面内私有类型就近定义。

## 4. API 层

- `src/api/<resource>.ts`：每个导出函数对应一个后端命令，只做 `invoke<T>("command", { ... })`，返回 `Promise<T>`，不写业务逻辑、不改字段。
- 每个函数上方用一行注释写明对应的 Rust 命令与入参类型，例如：
  ```ts
  /** 对应 search_nodes(q: NodeQuery) */
  export const searchNodes = (q: NodeQuery) =>
    invoke<Node[]>("search_nodes", { q });
  ```
- 后端新增/改名命令时，同一提交内同步 `api/`、`types/` 和调用处（前端适配阶段）。
- 调用方统一用 `try / catch` 处理，展示后端返回的中文错误字符串；不在 api 层吞错。

## 5. Vue SFC

- 文件块顺序固定：`<script setup lang="ts">` → `<template>` → `<style scoped>`。
- 一律 `<script setup lang="ts">`，不写 Options API，不用 `defineComponent` 包裹页面组件。
- `defineProps` / `defineEmits` 用类型声明：
  ```ts
  const props = defineProps<{ kind: string }>();
  const emit = defineEmits<{ close: [] }>();
  ```
- 状态用 `ref` / `computed`；只有需要响应式引用的 DOM（如 `iframeRef`）才用 `ref<HTMLElement | null>(null)`。
- 模板里不写多行表达式和多步业务逻辑，复杂判断抽成 `computed` 或函数；`v-for` 必须有稳定 `:key`（禁止用 index 作为可重排列表的 key）。
- 组件内私有子组件用 `PascalCase` 导入；跨目录通过 `@/` 别名引用，禁止长串 `../../`。
- `v-html` 只允许渲染经 `DOMPurify.sanitize` 清洗后的内容（插件输出、Markdown 渲染等），且必须保留白名单标签/属性；禁止直接渲染后端原样 HTML。
- `onMounted` / `watch` 注册的定时器、事件监听、异步回调在 `onBeforeUnmount` 中清理；异步回调里注意组件已卸载的情况。
- 样式：
  - 组件样式一律 `<style scoped>`，全局样式只在 `src/editor/style.css` 这类明确的基础样式文件中写。
  - 类名 `kebab-case`，避免行内 `style="..."`（公共样式类和 CSS 变量替代）；测试页可暂时保留现状，新业务页按此执行。
  - 颜色、圆角、阴影尽量复用现有值（#3b82f6 主色、#e2e8f0 边框等），不散落魔数。
- 格式化：2 空格缩进、双引号、语句结尾分号、多行结构保留尾随逗号、行宽约 80、UTF-8 / LF（与现有代码一致）。

## 6. 注释与日志

- 注释用中文，说明"为什么/约束"，不复述代码。
- 删除被注释掉的整段死代码；临时调试用 `console.warn/error`，提交前清掉 `console.log`。
- 重要交互（插件加载失败、通信超时）给用户可见的错误状态，不只写 console。

## 7. 构建与检查

目前没有接入 ESLint / Prettier，工具链为 `vue-tsc` + `vite`。提交前必跑：

```bash
pnpm build        # vue-tsc --noEmit && vite build，类型错误会直接失败
pnpm dev          # 本地运行验证交互
```

后续引入 ESLint / Prettier 时以本规范为准配置（双引号、分号、尾随逗号、宽度 80），并在 `package.json` 增加 `lint` 脚本；在此之前格式靠人工保持，不做全量重排提交，避免污染 blame。

## 8. 与后端的契约

- 所有跨进程数据结构以 `src-tauri/src/model/` 和 `services/**` 的 serde 结构为准；字段增删改必须同时改 `src/types/` 对应接口。
- `time` 字段是 RFC3339 字符串；可空字段用 `T | null`，可选查询参数用 `param?: T`（对应 Rust `Option<T>` 且前端省略该 key）。
- 分页参数扁平传递：`{ limit, offset, order_by }` 直接展开在查询对象上（对应 Rust `#[serde(flatten)] page: Option<Pagination>`）；`order_by` 前缀 `-` 表示倒序。
- 插件相关 API 与契约见 `docs/plugin.md`，笔记编辑与插件标签方案见 `docs/note-editor.md`：`api/plugin.ts` 只做薄封装，插件列表、笔记动态标签与左侧插件 UI 按钮开关通过 Pinia `stores/plugin.ts` 共享状态；旧 `plugin_db`/CodeMirror 插件能力已废弃，禁止再引用。
