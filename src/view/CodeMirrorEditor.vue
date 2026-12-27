<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from "vue";
import { EditorView } from "@codemirror/view";
import { createEditor } from "@/editor/editor_manager";

const container = ref<HTMLElement | null>(null);
let view: EditorView | null = null;

const initialDoc = `
# 插件测试


这是一段**加粗**文字。

<hello_wasm />

上面是 WASM 插件渲染的内容。

继续写。

<hello_wasm_db />

同一个插件出现两次（应该命中缓存）。
<hello_wasm_para>
<path>xxxx</path>
aaa
</hello_wasm_para>
`;

onMounted(() => {
  if (!container.value) return;
  view = createEditor(container.value, initialDoc);
});

onBeforeUnmount(() => {
  view?.destroy();
  view = null;
});
</script>

<template>
  <main style="padding: 20px; font-family: sans-serif">
    <h1>Live Preview 最小版</h1>
    <p style="color: #888">
      光标点到 <code># 标题一</code> 那行 → 显示源码； 点到别处 → 隐藏
      <code>#</code> 和 <code>**</code>。
    </p>
    <div
      ref="container"
      style="border: 1px solid #ccc; min-height: 400px"
    ></div>
  </main>
</template>
