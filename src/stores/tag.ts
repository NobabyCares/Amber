import { defineStore } from "pinia";
import { identityTagApi, tagApi } from "@/api";
import type { Tag } from "@/types";

interface TagState {
  /** 标签列表页使用 */
  tags: Tag[];
  loading: boolean;
  /** 输入框候选 */
  candidates: Tag[];
  /** identity_id -> 已打标签（node.id / note.id 共用全局 id） */
  byIdentity: Record<number, Tag[]>;
}

export const useTagStore = defineStore("tag", {
  state: (): TagState => ({
    tags: [],
    loading: false,
    candidates: [],
    byIdentity: {},
  }),

  actions: {
    async loadTags(name = "") {
      this.loading = true;
      try {
        this.tags = await tagApi.searchTags({
          name: name.trim() || undefined,
          limit: 200,
          order_by: "name",
        });
      } finally {
        this.loading = false;
      }
    },

    /** 拉取某个 identity 的标签；已有缓存且非强制时跳过 */
    async ensureIdentityTags(identityId: number, force = false) {
      if (!force && this.byIdentity[identityId]) return;
      const tags = await identityTagApi.getTagsOfIdentity({
        identity_id: identityId,
        limit: 200,
        order_by: "name",
      });
      this.byIdentity[identityId] = tags;
    },

    async searchCandidates(name: string) {
      this.candidates = await tagApi.searchTags({
        name: name.trim() || undefined,
        limit: 20,
        order_by: "name",
      });
    },

    async createTag(rawName: string): Promise<Tag> {
      const name = rawName.trim();
      if (!name) throw new Error("标签名不能为空");
      const id = await tagApi.insertTag({ id: 0, name });
      // 名字已存在时 insert 幂等返回同一个 id
      return { id, name };
    },

    /** 给 identity 添加一个已存在的标签（乐观更新，失败回滚） */
    addTag(identityId: number, tag: Tag) {
      const list = this.byIdentity[identityId] ?? [];
      if (list.some((t) => t.id === tag.id)) return Promise.resolve();
      this.byIdentity[identityId] = [...list, tag];
      return identityTagApi
        .updateForIdentity({
          identity_id: identityId,
          add_tag_ids: [tag.id],
          remove_tag_ids: [],
        })
        .catch((e) => {
          this.byIdentity[identityId] = (this.byIdentity[identityId] ?? []).filter(
            (t) => t.id !== tag.id,
          );
          throw e;
        });
    },

    /** 输入新名字：插入标签后给 identity 打上 */
    async createAndAddTag(identityId: number, rawName: string) {
      const name = rawName.trim();
      if (!name) return;
      const existing = (this.byIdentity[identityId] ?? []).find(
        (t) => t.name === name,
      );
      if (existing) return;
      const created = await this.createTag(name);
      await this.addTag(identityId, created);
    },

    removeTag(identityId: number, tagId: number) {
      const previous = this.byIdentity[identityId] ?? [];
      const target = previous.find((t) => t.id === tagId);
      if (!target) return Promise.resolve();
      this.byIdentity[identityId] = previous.filter((t) => t.id !== tagId);
      return identityTagApi
        .updateForIdentity({
          identity_id: identityId,
          add_tag_ids: [],
          remove_tag_ids: [tagId],
        })
        .catch((e) => {
          this.byIdentity[identityId] = [...previous];
          throw e;
        });
    },
  },
});
