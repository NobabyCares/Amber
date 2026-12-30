import {
  Node,
  mergeAttributes,
  type JSONContent,
} from "@tiptap/core";
import { Fragment, type Node as ProseMirrorNode } from "@tiptap/pm/model";
import { Plugin, PluginKey, type EditorState, type Transaction } from "@tiptap/pm/state";
import { VueNodeViewRenderer } from "@tiptap/vue-3";
import PluginTagView from "./PluginTagView.vue";
import {
  findPluginTagsInText,
  formatPluginTagSource,
  normalizePluginKindSpecs,
  type PluginKindSpec,
  type PluginTagMatch,
} from "@/plugins/tagSyntax";

const PLUGIN_TAG_SYNC_META = "amberNormalizePluginTags";

type PluginTagViewMode = "split" | "source" | "render";

function normalizeViewMode(value: unknown): PluginTagViewMode {
  return value === "source" || value === "render" ? value : "split";
}

export interface PluginTagOptions {
  /** 插件列表变化时由外部提供最新的标签识别规则 */
  getSpecs: () => PluginKindSpec[];
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    pluginTag: {
      normalizePluginTags: () => ReturnType;
    };
  }
}

interface ParagraphChange {
  pos: number;
  size: number;
  replacement: ProseMirrorNode[];
}

function hasMeaningfulContent(nodes: ProseMirrorNode[]): boolean {
  return nodes.some(
    (node) => !node.isText || (node.text ?? "").trim().length > 0,
  );
}

function makeTextNode(
  text: string,
  marks: readonly import("@tiptap/pm/model").Mark[],
  state: EditorState,
): ProseMirrorNode | null {
  if (!text) return null;
  return state.schema.text(text, marks);
}

function convertParagraph(
  paragraph: ProseMirrorNode,
  specs: PluginKindSpec[],
  state: EditorState,
): ProseMirrorNode[] | null {
  const blocks: ProseMirrorNode[] = [];
  let inline: ProseMirrorNode[] = [];
  let foundTag = false;

  const flushInline = () => {
    if (!inline.length) return;
    if (hasMeaningfulContent(inline)) {
      blocks.push(paragraph.type.create(paragraph.attrs, Fragment.fromArray(inline)));
    }
    inline = [];
  };

  paragraph.forEach((child) => {
    if (child.isText && !child.marks.some((mark) => mark.type.name === "code")) {
      const text = child.text ?? "";
      const matches = findPluginTagsInText(text, specs);
      if (matches.length) {
        foundTag = true;
        let cursor = 0;
        for (const match of matches) {
          const before = text.slice(cursor, match.start);
          const beforeNode = makeTextNode(before, child.marks, state);
          if (beforeNode) inline.push(beforeNode);
          flushInline();

          const pluginType = state.schema.nodes.pluginTag;
          if (pluginType) {
            blocks.push(
              pluginType.create({
                kind: match.kind,
                content: match.content,
                kindClose: match.kindClose,
                index: null,
              }),
            );
          }
          cursor = match.end;
        }
        const rest = text.slice(cursor);
        const restNode = makeTextNode(rest, child.marks, state);
        if (restNode) inline.push(restNode);
        return;
      }
    }
    inline.push(child);
  });

  flushInline();
  if (!foundTag) return null;
  return blocks;
}

function findParagraphChanges(
  state: EditorState,
  specs: PluginKindSpec[],
): ParagraphChange[] {
  const changes: ParagraphChange[] = [];
  state.doc.forEach((child, offset) => {
    if (child.type.name !== "paragraph") return;
    const replacement = convertParagraph(child, specs, state);
    if (!replacement) return;
    changes.push({ pos: offset, size: child.nodeSize, replacement });
  });
  return changes;
}

function normalizePluginTagsInState(
  state: EditorState,
  specs: PluginKindSpec[],
): Transaction | null {
  if (!specs.length) return null;
  const changes = findParagraphChanges(state, specs);
  if (!changes.length) return null;

  const tr = state.tr;
  // 从后往前替换，保证前面的位置不受长度变化影响
  for (let i = changes.length - 1; i >= 0; i -= 1) {
    const change = changes[i];
    if (!change) continue;
    tr.replaceWith(
      change.pos,
      change.pos + change.size,
      Fragment.fromArray(change.replacement),
    );
  }
  return tr;
}

export const PluginTag = Node.create<PluginTagOptions>({
  name: "pluginTag",
  group: "block",
  atom: true,
  selectable: true,
  draggable: false,

  addOptions() {
    return {
      getSpecs: () => [],
    };
  },

  addAttributes() {
    return {
      kind: {
        default: "",
        parseHTML: (element: HTMLElement) =>
          element.getAttribute("data-kind") ?? "",
        renderHTML: (attributes: Record<string, unknown>) =>
          attributes.kind ? { "data-kind": String(attributes.kind) } : {},
      },
      content: {
        default: "",
        parseHTML: (element: HTMLElement) =>
          element.getAttribute("data-content") ?? "",
        renderHTML: (attributes: Record<string, unknown>) =>
          typeof attributes.content === "string" && attributes.content
            ? { "data-content": attributes.content }
            : {},
      },
      kindClose: {
        default: true,
        parseHTML: (element: HTMLElement) =>
          element.getAttribute("data-kind-close") !== "false",
        renderHTML: (attributes: Record<string, unknown>) => ({
          "data-kind-close": attributes.kindClose ? "true" : "false",
        }),
      },
      index: {
        default: null,
        parseHTML: (element: HTMLElement) => {
          const raw = element.getAttribute("data-index");
          if (!raw) return null;
          const parsed = Number(raw);
          return Number.isInteger(parsed) && parsed > 0 ? parsed : null;
        },
        renderHTML: (attributes: Record<string, unknown>) =>
          typeof attributes.index === "number"
            ? { "data-index": String(attributes.index) }
            : {},
      },
      /** 非空表示源码当前未落在已安装插件的 WASM 标签范围内，按原文展示并导出 */
      rawSource: {
        default: null,
        parseHTML: (element: HTMLElement) =>
          element.hasAttribute("data-raw-source")
            ? element.getAttribute("data-raw-source") ?? ""
            : null,
        renderHTML: (attributes: Record<string, unknown>) =>
          typeof attributes.rawSource === "string"
            ? { "data-raw-source": attributes.rawSource }
            : {},
      },
      viewMode: {
        default: "split",
        parseHTML: (element: HTMLElement) =>
          normalizeViewMode(element.getAttribute("data-view-mode")),
        renderHTML: (attributes: Record<string, unknown>) => ({
          "data-view-mode": normalizeViewMode(attributes.viewMode),
        }),
      },
    };
  },

  parseHTML() {
    return [{ tag: "div[data-plugin-tag]" }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      "div",
      mergeAttributes(HTMLAttributes, { "data-plugin-tag": "" }),
    ];
  },

  renderMarkdown(node: JSONContent) {
    const attrs = (node.attrs ?? {}) as Record<string, unknown>;
    if (typeof attrs.rawSource === "string") return attrs.rawSource;
    return formatPluginTagSource({
      kind: typeof attrs.kind === "string" ? attrs.kind : "",
      kindClose: attrs.kindClose !== false,
      content: typeof attrs.content === "string" ? attrs.content : "",
    });
  },

  addNodeView() {
    return VueNodeViewRenderer(PluginTagView);
  },

  addCommands() {
    return {
      normalizePluginTags:
        () =>
        ({ tr, dispatch }) => {
          if (dispatch) {
            tr.setMeta(PLUGIN_TAG_SYNC_META, true);
            dispatch(tr);
          }
          return true;
        },
    };
  },

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: new PluginKey("pluginTagNormalizer"),
        appendTransaction: (transactions, _oldState, newState) => {
          const shouldNormalize = transactions.some(
            (transaction) =>
              transaction.docChanged ||
              transaction.getMeta(PLUGIN_TAG_SYNC_META) === true,
          );
          if (!shouldNormalize) return null;
          const specs = normalizePluginKindSpecs(this.options.getSpecs());
          if (!specs.length) return null;
          const tr = normalizePluginTagsInState(newState, specs);
          if (!tr || !tr.docChanged) return null;
          return tr;
        },
      }),
    ];
  },
});

export type { PluginTagMatch };
