# 项目文档

| 文档 | 内容 |
| --- | --- |
| [backend-plan.md](./backend-plan.md) | 后端重构方案：数据层、全局标签、note↔node 绑定、迁移与命令 |
| [frontend-plan.md](./frontend-plan.md) | 前端方案：布局、视觉 token、交互、Rust 命令联动、依赖与运行方式 |
| [plugin.md](./plugin.md) | WASM 插件需求与后端契约：目录/manifest、WASM 接口、导入校验、沙箱、UI 协议、备份与命令 |
| [note-editor.md](./note-editor.md) | 笔记编辑器方案：Tiptap Markdown 双向转换、动态插件标签块、多实例选择、侧边栏 UI 与测试 |
| [standards/backend.md](./standards/backend.md) | Rust / Tauri 后端代码规范 |
| [standards/frontend.md](./standards/frontend.md) | Vue 3 / TypeScript 前端代码规范 |

规范与方案的冲突处理：新代码一律按规范写；存量代码在按 `backend-plan.md` 重构时顺带改成合规，不单独做全量格式化提交。
