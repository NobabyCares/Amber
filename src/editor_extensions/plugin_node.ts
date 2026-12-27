// src/editor_extensions/plugin_node.ts
import { Node, mergeAttributes } from "@tiptap/core";
import { VueNodeViewRenderer } from "@tiptap/vue-3";
import PluginView from "./PluginView.vue";

export const PluginNode = Node.create({
  name: "plugin",
  group: "block", 
  atom: true, // ★ 必须加回来，否则整个编辑器 DOM 结构会崩溃

  addAttributes() {
    return {
      kind: { default: "hello_wasm", parseHTML: (el) => el.getAttribute("data-kind") },
      content: { default: "", parseHTML: (el) => el.getAttribute("data-content") },
    };
  },
  parseHTML() {
    return [{ tag: 'div[data-type="plugin"]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-type": "plugin" })];
  },
  addNodeView() {
    return VueNodeViewRenderer(PluginView);
  },
});
