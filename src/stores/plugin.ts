import { defineStore } from "pinia";
import { pluginApi } from "@/api";
import type { PluginInfo, WebView2Status } from "@/types";

const NOTE_UI_KEY = "amber.pluginNoteUi";

/** 记录在左侧导航“笔记”下方显示 UI 按钮的插件实例（编号 + kind 唯一确定实例） */
export interface NoteUiPluginRef {
  index: number;
  kind: string;
}

function readNoteUiRefs(): NoteUiPluginRef[] {
  try {
    const raw = localStorage.getItem(NOTE_UI_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const refs: NoteUiPluginRef[] = [];
    for (const item of parsed) {
      if (!item || typeof item !== "object") continue;
      const index = "index" in item ? Number(item.index) : NaN;
      const kind = "kind" in item ? item.kind : undefined;
      if (
        Number.isInteger(index) &&
        index > 0 &&
        typeof kind === "string" &&
        kind.length > 0
      ) {
        refs.push({ index, kind });
      }
    }
    return refs;
  } catch {
    return [];
  }
}

function writeNoteUiRefs(refs: NoteUiPluginRef[]) {
  try {
    localStorage.setItem(NOTE_UI_KEY, JSON.stringify(refs));
  } catch {
    /* 存储不可用时忽略 */
  }
}

function refKey(index: number, kind: string): string {
  return `${index}:${kind}`;
}

interface PluginState {
  plugins: PluginInfo[];
  noteUiRefs: NoteUiPluginRef[];
  webview2: WebView2Status | null;
  loading: boolean;
  refreshing: boolean;
  importing: boolean;
  backingUp: boolean;
  loaded: boolean;
  error: string;
}

export const usePluginStore = defineStore("plugin", {
  state: (): PluginState => ({
    plugins: [],
    noteUiRefs: readNoteUiRefs(),
    webview2: null,
    loading: false,
    refreshing: false,
    importing: false,
    backingUp: false,
    loaded: false,
    error: "",
  }),

  getters: {
    /** 当前仍存在、有效且开启侧边栏按钮的已选插件（供左侧导航按钮使用） */
    noteUiPlugins(state): PluginInfo[] {
      if (!state.noteUiRefs.length) return [];
      const result: PluginInfo[] = [];
      const seen = new Set<string>();
      const push = (plugin: PluginInfo) => {
        const key = refKey(plugin.index, plugin.kind);
        if (seen.has(key)) return;
        seen.add(key);
        result.push(plugin);
      };
      for (const ref of state.noteUiRefs) {
        const matched =
          state.plugins.find(
            (plugin) => plugin.index === ref.index && plugin.kind === ref.kind,
          ) ??
          state.plugins.find((plugin) => plugin.index === ref.index) ??
          state.plugins.find((plugin) => plugin.kind === ref.kind);
        if (matched) {
          if (!matched.valid || matched.manifest?.ui !== true) continue;
          push(matched);
        } else if (!state.loaded) {
          // 插件列表尚未返回或加载失败时先用本地记录生成按钮，避免左侧导航按钮闪烁消失
          push({
            index: ref.index,
            kind: ref.kind,
            manifest: null,
            valid: true,
            error: null,
          });
        }
      }
      return result;
    },
  },

  actions: {
    async load(force = false) {
      if (this.loading || (this.loaded && !force)) return;
      this.loading = true;
      this.error = "";
      try {
        const [plugins, webview2] = await Promise.all([
          pluginApi.listPlugins(),
          pluginApi.getWebView2Status().catch(() => null),
        ]);
        this.plugins = plugins;
        this.webview2 = webview2;
        this.loaded = true;
      } catch (e) {
        this.error = String(e);
        throw e;
      } finally {
        this.loading = false;
      }
    },

    async refresh(): Promise<PluginInfo[]> {
      if (this.refreshing) return this.plugins;
      this.refreshing = true;
      this.error = "";
      try {
        this.plugins = await pluginApi.refreshPlugins();
        this.loaded = true;
        return this.plugins;
      } catch (e) {
        this.error = String(e);
        throw e;
      } finally {
        this.refreshing = false;
      }
    },

    async importZip(zipPath: string): Promise<PluginInfo> {
      if (this.importing) throw new Error("正在导入插件，请稍候");
      this.importing = true;
      this.error = "";
      try {
        const info = await pluginApi.importPlugin(zipPath);
        await this.load(true);
        return info;
      } catch (e) {
        this.error = String(e);
        throw e;
      } finally {
        this.importing = false;
      }
    },

    async backup(targetPath: string): Promise<string> {
      if (this.backingUp) throw new Error("正在备份插件，请稍候");
      this.backingUp = true;
      try {
        return await pluginApi.backupPlugins(targetPath);
      } finally {
        this.backingUp = false;
      }
    },

    getUiUrl(kind: string, index?: number): Promise<string> {
      return pluginApi.getPluginUiUrl(kind, index);
    },

    /** 从 localStorage 重新读取开关记录，避免启动时序或多窗口写入导致状态滞后 */
    syncNoteUiRefs() {
      const refs = readNoteUiRefs();
      if (
        refs.length === this.noteUiRefs.length &&
        refs.every((ref, i) => {
          const current = this.noteUiRefs[i];
          return (
            current !== undefined &&
            current.index === ref.index &&
            current.kind === ref.kind
          );
        })
      ) {
        return;
      }
      this.noteUiRefs = refs;
    },

    isNoteUiEnabled(index: number, kind: string): boolean {
      const key = refKey(index, kind);
      return this.noteUiRefs.some((ref) => refKey(ref.index, ref.kind) === key);
    },

    setNoteUiEnabled(index: number, kind: string, enabled: boolean) {
      const key = refKey(index, kind);
      const exists = this.noteUiRefs.some(
        (ref) => refKey(ref.index, ref.kind) === key,
      );
      if (enabled && !exists) {
        this.noteUiRefs.push({ index, kind });
      } else if (!enabled && exists) {
        this.noteUiRefs = this.noteUiRefs.filter(
          (ref) => refKey(ref.index, ref.kind) !== key,
        );
      } else {
        return;
      }
      writeNoteUiRefs(this.noteUiRefs);
    },
  },
});
