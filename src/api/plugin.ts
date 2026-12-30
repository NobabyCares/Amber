import { invoke } from "@tauri-apps/api/core";
import type {
  DispatchResult,
  PluginArgs,
  PluginInfo,
  WebView2Status,
} from "../types";

/** 对应 list_plugins() */
export const listPlugins = () => invoke<PluginInfo[]>("list_plugins");

/** 对应 refresh_plugins() */
export const refreshPlugins = () => invoke<PluginInfo[]>("refresh_plugins");

/** 对应 import_plugin(zip_path: string) */
export const importPlugin = (zipPath: string) =>
  invoke<PluginInfo>("import_plugin", { zipPath });

/** 对应 dispatch_dynamic_tag(args: PluginArgs) */
export const dispatchDynamicTag = (args: PluginArgs) =>
  invoke<DispatchResult>("dispatch_dynamic_tag", { args });

/** 对应 get_plugin_style(args: PluginArgs) */
export const getPluginStyle = (args: PluginArgs) =>
  invoke<string>("get_plugin_style", { args });

/** 对应 get_plugin_ui_url(kind: string, index?: number) */
export const getPluginUiUrl = (kind: string, index?: number) =>
  invoke<string>("get_plugin_ui_url", { kind, index: index ?? null });

/** 对应 backup_plugins(target_path: string) */
export const backupPlugins = (targetPath: string) =>
  invoke<string>("backup_plugins", { targetPath });

/** 对应 get_webview2_status() */
export const getWebView2Status = () =>
  invoke<WebView2Status>("get_webview2_status");
