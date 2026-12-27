<!-- src/view/TiptapTest.vue -->
<script setup lang="ts">
import { useEditor, EditorContent } from "@tiptap/vue-3";
import StarterKit from "@tiptap/starter-kit";
import { PluginNode } from "@/editor_extensions/plugin_node";

const editor = useEditor({
  content: `
    <p>你可以像普通文本一样，用鼠标选中上方的渲染结果并复制！</p>
        <div data-type="plugin" data-kind="hello_wasm_file"></div>
  `,
  extensions: [StarterKit, PluginNode],
});

// ★ 提供插入带参数插件的按钮方法
function insertParaPlugin() {
  editor.value
    ?.chain()
    .focus()
    .insertContent({
      type: "plugin",
      attrs: {
        kind: "hello_wasm_para",
        content: "<path>默认路径</path>默认内容",
      },
    })
    .run();
}
</script>

<template>
  <div style="padding: 20px">
    <h2>Tiptap 插件测试</h2>

    <!-- 工具栏 -->
    <div style="margin-bottom: 12px">
      <button
        @click="insertParaPlugin"
        style="padding: 4px 8px; cursor: pointer"
      >
        插入带参数的 Para 插件
      </button>
    </div>

    <div
      style="
        border: 1px solid #ccc;
        min-height: 300px;
        padding: 12px;
        border-radius: 6px;
      "
    >
      <editor-content :editor="editor" />
    </div>
  </div>
</template>

<style>
/* 保持之前的绝杀 CSS 不变 */
.ProseMirror,
.ProseMirror-focused {
  outline: none !important;
}
.ProseMirror-selectednode {
  outline: none !important;
  background: transparent !important;
  box-shadow: none !important;
}
.ProseMirror-selectednode::selection,
.ProseMirror-selectednode *::selection {
  background: transparent !important;
}
.ProseMirror-gapcursor {
  display: none !important;
}
</style>
