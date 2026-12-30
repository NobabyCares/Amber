// 与 Rust 后端 model / serde 输出保持一致

export interface Node {
  id: number;
  store_house_id: number | null;
  hidden: boolean;
  name: string;
  hash: string;
  path: string;
  file_type: string;
  create_time: string;
  total_minute: number;
  score: number;
  description: string | null;
  last_time: string | null;
}

export interface Note {
  id: number;
  name: string;
  path: string;
  author: string;
  create_time: string;
  update_time: string;
}

/** load_note / save_note 的正文载体 */
export interface NoteData {
  id: number;
  name: string;
  content: string;
}

export interface FileQuery {
  id: number;
  name: string;
}

export interface Tag {
  id: number;
  name: string;
}

export interface StoreHouse {
  id: number;
  count: number;
  name: string;
  path: string[];
  create_time: string;
}

/** get_identity 返回：按类型分组的实体数组 */
export interface TaggedIdentities {
  node: Node[];
  note: Note[];
}

// ===== 插件相关类型（与后端 docs/plugin.md 保持一致） =====

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  author: string | null;
  description: string | null;
  kind: string;
  ui: boolean;
  kind_close: boolean;
}

/** list_plugins / refresh_plugins / import_plugin 返回的插件实例 */
export interface PluginInfo {
  index: number;
  kind: string;
  manifest: PluginManifest | null;
  valid: boolean;
  error: string | null;
}

export interface PluginArgs {
  index?: number;
  kind: string;
  content?: string;
}

export interface DispatchResult {
  html: string;
  css: string;
}

export interface WebView2Status {
  version: string;
  sufficient: boolean;
}
