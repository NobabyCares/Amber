# 项目文档

| 文档 | 内容 |
| --- | --- |
| [backend-plan.md](./backend-plan.md) | 后端重构方案：数据层、全局标签、note↔node 绑定、迁移与命令 |
| [frontend-plan.md](./frontend-plan.md) | 前端方案：布局、视觉 token、交互、Rust 命令联动、依赖与运行方式 |
| [standards/backend.md](./standards/backend.md) | Rust / Tauri 后端代码规范 |
| [standards/frontend.md](./standards/frontend.md) | Vue 3 / TypeScript 前端代码规范 |

规范与方案的冲突处理：新代码一律按规范写；存量代码在按 `backend-plan.md` 重构时顺带改成合规，不单独做全量格式化提交。
