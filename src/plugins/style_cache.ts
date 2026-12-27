import { pluginApi } from "@/api";

const cache = new Map<string, string>();

export async function getPluginCss(kind: string): Promise<string> {
  if (cache.has(kind)) return cache.get(kind)!;

  try {
    // ✅ 走后端 api，并且适配后端要求的 PluginArgs 结构
    const css = await pluginApi.getPluginStyle({ kind, content: "" });
    cache.set(kind, css);
    return css;
  } catch {
    cache.set(kind, "");
    return "";
  }
}
