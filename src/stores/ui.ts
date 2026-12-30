import { defineStore } from "pinia";
import { systemApi } from "@/api";

export type ThemeMode = "light" | "dark" | "system";

const KEYS = {
  theme: "amber.theme",
  fontSize: "amber.fontSize",
  serif: "amber.readingSerif",
  sidebar: "amber.sidebarCollapsed",
  noteRoot: "amber.noteRoot",
} as const;

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* 存储不可用时忽略 */
  }
}

function remove(key: string) {
  try {
    localStorage.removeItem(key);
  } catch {
    /* 存储不可用时忽略 */
  }
}

const media =
  typeof window !== "undefined" && window.matchMedia
    ? window.matchMedia("(prefers-color-scheme: dark)")
    : null;

interface UiState {
  theme: ThemeMode;
  fontSize: number;
  serif: boolean;
  sidebarCollapsed: boolean;
  noteRoot: string;
}

export const useUiStore = defineStore("ui", {
  state: (): UiState => ({
    theme: (read(KEYS.theme) as ThemeMode) || "system",
    fontSize: Number(read(KEYS.fontSize)) || 16,
    serif: read(KEYS.serif) !== "0",
    sidebarCollapsed: read(KEYS.sidebar) === "1",
    noteRoot: read(KEYS.noteRoot) || "",
  }),

  getters: {
    resolvedTheme(state): "light" | "dark" {
      if (state.theme === "system") return media?.matches ? "dark" : "light";
      return state.theme;
    },
  },

  actions: {
    init() {
      this.applyTheme();
      media?.addEventListener("change", () => {
        if (this.theme === "system") this.applyTheme();
      });
      // 恢复上一次的笔记根目录到后端状态（后端未持久化 NoteRoot）
      if (this.noteRoot) {
        systemApi.setNoteRoot(this.noteRoot).catch(() => {
          // 目录不可用时清掉旧记录，避免界面显示一个后端并未生效的路径
          this.noteRoot = "";
          remove(KEYS.noteRoot);
        });
      }
    },

    applyTheme() {
      const root = document.documentElement;
      const resolved = this.resolvedTheme;
      root.dataset.theme = resolved;
      root.classList.toggle("dark", resolved === "dark");
      root.style.setProperty("--reading-size", `${this.fontSize}px`);
      root.style.setProperty(
        "--font-reading",
        this.serif ? "var(--font-serif)" : "var(--font-ui)",
      );
    },

    setTheme(mode: ThemeMode) {
      this.theme = mode;
      write(KEYS.theme, mode);
      this.applyTheme();
    },

    setFontSize(size: number) {
      this.fontSize = Math.min(20, Math.max(14, Math.round(size)));
      write(KEYS.fontSize, String(this.fontSize));
      this.applyTheme();
    },

    setSerif(value: boolean) {
      this.serif = value;
      write(KEYS.serif, value ? "1" : "0");
      this.applyTheme();
    },

    toggleSidebar() {
      this.sidebarCollapsed = !this.sidebarCollapsed;
      write(KEYS.sidebar, this.sidebarCollapsed ? "1" : "0");
    },

    async setNoteRoot(path: string) {
      const saved = await systemApi.setNoteRoot(path);
      this.noteRoot = saved;
      write(KEYS.noteRoot, saved);
    },
  },
});
