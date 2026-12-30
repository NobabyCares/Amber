import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import path from "node:path";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [vue()],

  // 显式预构建运行时依赖，避免 dev 首次打开时因“发现新依赖”中途重载页面导致路由/Pinia 报错
  optimizeDeps: {
    include: [
      "@element-plus/icons-vue",
      "@tauri-apps/api/core",
      "@tauri-apps/plugin-dialog",
      "@tauri-apps/plugin-opener",
      "@tiptap/extension-image",
      "@tiptap/extension-table",
      "@tiptap/extension-task-item",
      "@tiptap/extension-task-list",
      "@tiptap/markdown",
      "@tiptap/starter-kit",
      "@tiptap/vue-3",
      "dompurify",
      "element-plus",
      "element-plus/es/locale/lang/zh-cn",
      "pinia",
      "vue",
      "vue-router",
    ],
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,

  resolve: {                                           // ✅ 加
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1', // ✅ 直接写死，不要用 host || false
    hmr: {
      protocol: 'ws',
      host: '127.0.0.1', // ✅ HMR 也强制走 IPv4
    },
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
}));
