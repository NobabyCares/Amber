<script setup lang="ts">
import { ref } from "vue";
import { pluginApi } from "@/api";
import type { PluginManifest } from "@/types";

const plugins = ref<PluginManifest[]>([]);
const selectedKind = ref<string>("hello_wasm");
const htmlResult = ref<string>("");
const cssResult = ref<string>("");
const error = ref<string | null>(null);
const loading = ref(false);

// 1. 扫描插件列表
async function loadPlugins() {
  error.value = null;
  loading.value = true;
  try {
    // ✅ 走 api 层
    plugins.value = await pluginApi.listPlugins();
    console.log("📋 插件清单:", plugins.value);

    // 如果当前选中的不在列表里，默认选第一个
    if (
      plugins.value.length > 0 &&
      !plugins.value.find((p) => p.kind === selectedKind.value)
    ) {
      selectedKind.value = plugins.value[0].kind;
    }
  } catch (e) {
    error.value = String(e);
    console.error("❌ list_plugins 失败:", e);
  } finally {
    loading.value = false;
  }
}

// 2. 调 wasm 拿 HTML 和 CSS
async function dispatch() {
  error.value = null;
  htmlResult.value = "";
  cssResult.value = "";
  loading.value = true;

  try {
    // ✅ 必须构造 PluginArgs 对象
    const args = { kind: selectedKind.value, content: "" };

    // 拿 HTML
    htmlResult.value = await pluginApi.dispatchDynamicTag(args);
    console.log("🎨 HTML:", htmlResult.value);

    // 拿 CSS
    cssResult.value = await pluginApi.getPluginStyle(args);
    console.log("💅 CSS:", cssResult.value);
  } catch (e) {
    error.value = String(e);
    console.error("❌ dispatch 失败:", e);
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <main style="padding: 20px; font-family: sans-serif; max-width: 800px">
    <h1>WASM 插件测试</h1>

    <div style="display: flex; gap: 8px; margin-bottom: 16px">
      <button @click="loadPlugins" :disabled="loading">
        {{ loading ? "加载中..." : "扫描插件" }}
      </button>
      <select v-model="selectedKind" style="padding: 4px 8px">
        <option v-for="p in plugins" :key="p.kind" :value="p.kind">
          {{ p.name }} ({{ p.kind }})
        </option>
      </select>
      <button @click="dispatch" :disabled="loading || !selectedKind">
        执行 WASM
      </button>
    </div>

    <p v-if="error" style="color: red">❌ 错误：{{ error }}</p>

    <!-- 插件清单 -->
    <section v-if="plugins.length" style="margin-bottom: 16px">
      <h2>已加载插件 ({{ plugins.length }})</h2>
      <ul>
        <li v-for="p in plugins" :key="p.id">
          <strong>{{ p.name }}</strong> v{{ p.version }} — kind:
          <code>{{ p.kind }}</code>
        </li>
      </ul>
    </section>

    <p v-else-if="!loading && !error" style="color: #888">
      没有插件，点「扫描插件」试试
    </p>

    <!-- WASM 返回的 HTML -->
    <section v-if="htmlResult" style="margin-bottom: 16px">
      <h2>WASM 返回的 HTML（源码）</h2>
      <pre style="background: #f4f4f4; padding: 8px; overflow: auto">{{
        htmlResult
      }}</pre>

      <h2>渲染效果</h2>
      <component :is="'style'" v-if="cssResult">{{ cssResult }}</component>
      <div
        v-html="htmlResult"
        style="border: 1px dashed #ccc; padding: 12px; min-height: 40px"
      ></div>
    </section>

    <!-- CSS 源码 -->
    <section v-if="cssResult">
      <h2>插件 CSS（源码）</h2>
      <pre style="background: #f4f4f4; padding: 8px; overflow: auto">{{
        cssResult
      }}</pre>
    </section>
  </main>
</template>
