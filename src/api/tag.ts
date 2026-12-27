import { invoke } from "@tauri-apps/api/core";
import type { Tag } from "../types/entity";
import type { TagQuery } from "../types/query";

/** 对应 insert_tags(tag: Tag) */
export const insertTag = (tag: Tag) => invoke<number>("insert_tags", { tag });

/** 对应 search_tags(q: TagQuery) */
export const searchTags = (q: TagQuery) => invoke<Tag[]>("search_tags", { q });
