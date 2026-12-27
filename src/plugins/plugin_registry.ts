import { pluginApi } from "@/api";
import type { PluginManifest } from "@/types";

class PluginRegistry {
  manifests: PluginManifest[] = [];
  byKind = new Map<string, PluginManifest>();

  async load() {
    try {
      // ✅ 走 api 层，把 invoke 彻底干掉
      const list = await pluginApi.listPlugins();
      this.manifests = list;
      this.byKind.clear();
      for (const m of list) {
        this.byKind.set(m.kind, m);
      }
      console.log(`✅ 加载 ${list.length} 个插件`, list);
    } catch (e) {
      console.error("插件清单加载失败:", e);
    }
  }

  has(kind: string): boolean {
    return this.byKind.has(kind);
  }

  get(kind: string): PluginManifest | undefined {
    return this.byKind.get(kind);
  }
}

export const pluginRegistry = new PluginRegistry();
