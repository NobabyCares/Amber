// 对应后端 model
export interface Node {
  id: number;
  store_house_id: number;
  hidden: boolean;
  name: string;
  hash: string;
  path: string;
  file_type: string;
  create_time: string; // 后端 DateTime<Utc> 序列化为 ISO 字符串
  total_minute: number;
  score: number;
  description: string | null;
  last_time: string | null;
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
  crate_time: string;
}

export interface PluginArg {
  name: string;
  type: string;
  required: boolean;
}

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  author: string | null;
  description: string | null;
  kind: string;
  entry: string;
  style: string | null;
  kind_close: boolean;
  schema: string[];
  args: PluginArg[];
  ui: string | null;
}

export interface DbResponse {
  ok: boolean;
  rows?: Record<string, any>[];
  count?: number;
  affected?: number;
  last_insert_id?: number;
  error?: string;
}

export interface PluginArgs {
  kind: string;
  content: string;
}

export interface DbRequest {
  op: "select" | "insert" | "update" | "delete" | "count";
  table: string;
  where?: any[];
  data?: any;
  limit?: number;
  offset?: number;
  order_by?: string;
}
