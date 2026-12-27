import { invoke } from "@tauri-apps/api/core";
import type {
  PluginManifest,
  DbRequest,
  DbResponse,
  PluginArgs,
} from "../types/entity";
export interface WebView2Status {
  version: string;
  sufficient: boolean;
}

/** 对应 list_plugins() */
export const listPlugins = () => invoke<PluginManifest[]>("list_plugins");

/** 对应 dispatch_dynamic_tag(args: PluginArgs) */
export const dispatchDynamicTag = (args: PluginArgs) =>
  invoke<string>("dispatch_dynamic_tag", { args });

/** 对应 get_plugin_style(args: PluginArgs) */
export const getPluginStyle = (args: PluginArgs) =>
  invoke<string>("get_plugin_style", { args });

/** 对应 plugin_db_query(kind: String, request: DbRequest) */
export const pluginDbQuery = (kind: string, request: DbRequest) =>
  invoke<DbResponse>("plugin_db_query", { kind, request });
/** 对应 get_webview2_status() */
export const getWebView2Status = () =>
  invoke<WebView2Status>("get_webview2_status");
