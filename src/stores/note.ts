import { defineStore } from "pinia";
import { noteApi } from "@/api";
import type { Note } from "@/types";

export type SaveStatus = "idle" | "dirty" | "saving" | "saved" | "error";

interface NoteState {
  saveStatus: SaveStatus;
  savingNoteId: number | null;
}

export const useNoteStore = defineStore("note", {
  state: (): NoteState => ({
    saveStatus: "idle",
    savingNoteId: null,
  }),

  actions: {
    /** 新建一条笔记并返回其全局 id */
    async createNote(name: string, author = ""): Promise<number> {
      const title = name.trim() || "未命名笔记";
      return noteApi.insertNote({
        name: title,
        // note.path 需要有唯一值；正文文件路径由后端按 id + name 管理
        path: `note:${Date.now()}:${Math.random().toString(36).slice(2, 8)}`,
        author,
      });
    },

    async findNote(id: number): Promise<Note | null> {
      const rows = await noteApi.searchNotes({ id, limit: 1 });
      return rows[0] ?? null;
    },

    async save(
      noteId: number,
      name: string,
      content: string,
      meta?: { path: string; author: string },
    ) {
      this.saveStatus = "saving";
      this.savingNoteId = noteId;
      try {
        await noteApi.saveNote({ id: noteId, name, content });
        // 正文文件已写入；再同步数据库里的标题 / 更新时间（insert 按 path upsert）
        if (meta) {
          await noteApi.insertNote({
            name,
            path: meta.path,
            author: meta.author,
          });
        }
        this.saveStatus = "saved";
      } catch (e) {
        this.saveStatus = "error";
        throw e;
      } finally {
        this.savingNoteId = null;
      }
    },
  },
});
