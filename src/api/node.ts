import { invoke } from "@tauri-apps/api/core";
import type { Node } from "../types";
import type { NodeQuery } from "../types";
import type { CreateNodeQuery } from "../types";
import type { ScanResult } from "../types";

/** 对应 search_nodes(q: NodeQuery) */
export const searchNodes = (q: NodeQuery) =>
  invoke<Node[]>("search_nodes", { q });

/** 对应 upload_node(q: CreateNodeQuery) */
export const uploadNode = (q: CreateNodeQuery) =>
  invoke<ScanResult>("upload_node", { q });
