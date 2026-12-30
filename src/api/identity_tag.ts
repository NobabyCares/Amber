import { invoke } from "@tauri-apps/api/core";
import type {
  IdentityQuery,
  IdentityTagQuery,
  Tag,
  TaggedIdentities,
  UpdateIdentityTags,
  UpdateTagIdentities,
} from "../types";

/** 对应 get_tags(q: IdentityTagQuery) -> 某个身份的标签 */
export const getTagsOfIdentity = (q: IdentityTagQuery) =>
  invoke<Tag[]>("get_tags", { q });

/** 对应 get_identity(q: IdentityQuery) -> 某个标签下的 node / note */
export const getIdentitiesOfTag = (q: IdentityQuery) =>
  invoke<TaggedIdentities>("get_identity", { q });

/** 对应 update_for_tag(q: UpdateTagIdentities) */
export const updateForTag = (q: UpdateTagIdentities) =>
  invoke<void>("update_for_tag", { q });

/** 对应 update_for_identity(q: UpdateIdentityTags) */
export const updateForIdentity = (q: UpdateIdentityTags) =>
  invoke<void>("update_for_identity", { q });
