import { describe, expect, it } from "vitest";
import type { PluginInfo } from "@/types";
import {
  pluginInstancesForKind,
  pluginKindSpecs,
  resolvePluginIndex,
  validPluginInstancesForKind,
} from "./pluginRegistry";

function plugin(
  index: number,
  kind: string,
  valid = true,
  kindClose = true,
): PluginInfo {
  return {
    index,
    kind,
    valid,
    error: valid ? null : "损坏",
    manifest: {
      id: `${kind}-${index}`,
      name: `${kind} ${index}`,
      version: "1.0.0",
      author: null,
      description: null,
      kind,
      ui: false,
      kind_close: kindClose,
    },
  };
}

describe("pluginRegistry", () => {
  it("sorts instances by index and filters valid ones", () => {
    const plugins = [
      plugin(3, "hello_wasm", true),
      plugin(1, "hello_wasm", false),
      plugin(2, "hello_wasm", true),
    ];
    expect(pluginInstancesForKind(plugins, "hello_wasm").map((p) => p.index)).toEqual([
      1, 2, 3,
    ]);
    expect(
      validPluginInstancesForKind(plugins, "hello_wasm").map((p) => p.index),
    ).toEqual([2, 3]);
  });

  it("builds kind specs from lowest valid instance and keeps damaged kinds", () => {
    const plugins = [
      plugin(1, "echo_wasm", false, false),
      plugin(2, "echo_wasm", true, false),
      plugin(1, "hello_wasm", true, true),
      plugin(1, "bad kind", true, true),
    ];
    const specs = pluginKindSpecs(plugins);
    expect(specs).toEqual([
      { kind: "echo_wasm", kindClose: false },
      { kind: "hello_wasm", kindClose: true },
    ]);
  });

  it("resolves default index to lowest valid instance", () => {
    const plugins = [
      plugin(1, "hello_wasm", false),
      plugin(2, "hello_wasm", true),
      plugin(3, "hello_wasm", true),
    ];
    expect(resolvePluginIndex(plugins, "hello_wasm", null)).toBe(2);
    expect(resolvePluginIndex(plugins, "hello_wasm", 3)).toBe(3);
    expect(resolvePluginIndex(plugins, "hello_wasm", 1)).toBe(2);
    expect(resolvePluginIndex(plugins, "hello_wasm", 99)).toBe(2);
    expect(resolvePluginIndex(plugins, "missing", null)).toBeNull();
  });
});
