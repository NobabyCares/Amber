import type { PluginInfo } from "@/types";
import {
  PLUGIN_KIND_PATTERN,
  type PluginKindSpec,
} from "./tagSyntax";

/** 同一 kind 的实例按编号升序；损坏实例保留在列表里用于展示错误。 */
export function pluginInstancesForKind(
  plugins: readonly PluginInfo[],
  kind: string,
): PluginInfo[] {
  return plugins
    .filter((plugin) => plugin.kind === kind)
    .slice()
    .sort((a, b) => a.index - b.index);
}

export function validPluginInstancesForKind(
  plugins: readonly PluginInfo[],
  kind: string,
): PluginInfo[] {
  return pluginInstancesForKind(plugins, kind).filter((plugin) => plugin.valid);
}

/**
 * 每个 kind 生成一条标签识别规则：
 * - 有有效实例时取编号最小的有效实例的 manifest；
 * - 全部损坏时退回到编号最小的 manifest，让损坏插件标签仍能被识别并在原处报错。
 */
export function pluginKindSpecs(plugins: readonly PluginInfo[]): PluginKindSpec[] {
  const kinds = new Map<string, PluginInfo[]>();
  for (const plugin of plugins) {
    if (!plugin.manifest || !PLUGIN_KIND_PATTERN.test(plugin.kind)) continue;
    const list = kinds.get(plugin.kind) ?? [];
    list.push(plugin);
    kinds.set(plugin.kind, list);
  }

  const specs: PluginKindSpec[] = [];
  for (const [kind, list] of kinds) {
    const ordered = list.slice().sort((a, b) => a.index - b.index);
    const selected =
      ordered.find((plugin) => plugin.valid && plugin.manifest) ??
      ordered.find((plugin) => plugin.manifest);
    if (!selected?.manifest) continue;
    specs.push({ kind, kindClose: selected.manifest.kind_close });
  }
  return specs;
}

export function pluginDisplayName(plugin: PluginInfo): string {
  return plugin.manifest?.name || plugin.kind;
}

export function pluginInstanceLabel(plugin: PluginInfo): string {
  return `#${plugin.index} ${pluginDisplayName(plugin)}`;
}

/** 默认取编号最小的有效实例；显式编号只在仍有效时保留。 */
export function resolvePluginIndex(
  plugins: readonly PluginInfo[],
  kind: string,
  explicitIndex: number | null | undefined,
): number | null {
  const valid = validPluginInstancesForKind(plugins, kind);
  if (
    typeof explicitIndex === "number" &&
    Number.isInteger(explicitIndex) &&
    valid.some((plugin) => plugin.index === explicitIndex)
  ) {
    return explicitIndex;
  }
  return valid[0]?.index ?? null;
}
