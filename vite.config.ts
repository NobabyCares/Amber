import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import path from "node:path";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [vue()],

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
