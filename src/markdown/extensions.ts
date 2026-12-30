import StarterKit from "@tiptap/starter-kit";
import { Markdown } from "@tiptap/markdown";
import Image from "@tiptap/extension-image";
import { TableKit } from "@tiptap/extension-table";
import { TaskList } from "@tiptap/extension-task-list";
import { TaskItem } from "@tiptap/extension-task-item";
import { PluginTag } from "@/editor_extensions/PluginTag";
import type { PluginKindSpec } from "@/plugins/tagSyntax";

export interface NoteExtensionOptions {
  getPluginSpecs?: () => PluginKindSpec[];
}

/** 编辑器与 Markdown 转换层共用同一套 schema 配置。 */
export function createNoteExtensions(options: NoteExtensionOptions = {}) {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3, 4, 5, 6] },
    }),
    Markdown,
    Image,
    TableKit,
    TaskList,
    TaskItem.configure({ nested: true }),
    PluginTag.configure({
      getSpecs: options.getPluginSpecs ?? (() => []),
    }),
  ];
}
