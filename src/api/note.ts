import { invoke } from "@tauri-apps/api/core";
import type {
  FileQuery,
  InsertNoteQuery,
  Note,
  NoteData,
  NoteQuery,
} from "../types";

/** 对应 search_notes(q: NoteQuery) */
export const searchNotes = (q: NoteQuery) =>
  invoke<Note[]>("search_notes", { q });

/** 对应 insert(q: InsertNoteQuery) */
export const insertNote = (q: InsertNoteQuery) =>
  invoke<number>("insert", { q });

/** 对应 load_note(q: FileQuery) */
export const loadNote = (q: FileQuery) =>
  invoke<NoteData>("load_note", { q });

/** 对应 save_note(note: NoteData) */
export const saveNote = (note: NoteData) =>
  invoke<void>("save_note", { note });

/**
 * TODO backend: 以下绑定命令见 docs/backend-plan.md，后端注册前会 reject，
 * 调用方需 catch 并降级处理。
 */
export const bindNoteToNode = (note_id: number, node_id: number) =>
  invoke<void>("bind_note_to_node", { note_id, node_id });

export const noteOfNode = (node_id: number) =>
  invoke<Note | null>("note_of_node", { node_id });
