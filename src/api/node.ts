import { invoke } from "@tauri-apps/api/core";
import type { Node } from "../types/entity";
import type { NodeQuery } from "../types/query";
import type { CreateNodeQuery } from "../types/mutation";
import type { ScanResult } from "../types/response";

/** 对应 search_nodes(q: NodeQuery) */
export const searchNodes = (q: NodeQuery) =>
  invoke<Node[]>("search_nodes", { q });

/** 对应 upload_node(q: CreateNodeQuery) */
export const uploadNode = (q: CreateNodeQuery) =>
  invoke<ScanResult>("upload_node", { q });
