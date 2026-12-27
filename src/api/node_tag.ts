import { invoke } from "@tauri-apps/api/core";
import type { Node, Tag } from "../types/entity";
import type { NodeTagQuery } from "../types/query";
import type {
  UpdateNodeTagsQuery,
  UpdateTagNodesQuery,
} from "../types/mutation";

/** 对应 get_tags(q: NodeTagQuery) -> 查某节点的标签 */
export const getTags = (q: NodeTagQuery) => invoke<Tag[]>("get_tags", { q });

/** 对应 get_nodes(q: NodeTagQuery) -> 查某标签的节点 */
export const getNodes = (q: NodeTagQuery) => invoke<Node[]>("get_nodes", { q });

/** 对应 update_nodes(query: UpdateNodeTagsQuery) */
export const updateNodes = (query: UpdateNodeTagsQuery) =>
  invoke<void>("update_nodes", { query });

/** 对应 update_tags(query: UpdateTagNodesQuery) */
export const updateTags = (query: UpdateTagNodesQuery) =>
  invoke<void>("update_tags", { query });
