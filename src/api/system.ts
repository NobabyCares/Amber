import { invoke } from "@tauri-apps/api/core";
import { openPath } from "@tauri-apps/plugin-opener";

/** 对应 set_note_root(path: String) */
export const setNoteRoot = (path: string) =>
  invoke<string>("set_note_root", { path });

/** 用系统默认程序打开本地文件 */
export const openLocalFile = (path: string) => openPath(path);
