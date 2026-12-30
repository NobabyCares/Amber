import { invoke } from "@tauri-apps/api/core";
import type { Tag } from "../types";
import type { TagQuery } from "../types";

/** 对应 insert_tag(tag: Tag) */
export const insertTag = (tag: Tag) => invoke<number>("insert_tag", { tag });

/** 对应 search_tags(q: TagQuery) */
export const searchTags = (q: TagQuery) =>
  invoke<Tag[]>("search_tags", { q });

/** TODO backend: delete_tag 尚未注册，后端补齐后可启用 */
export const deleteTag = (id: number) =>
  invoke<void>("delete_tag", { id });
