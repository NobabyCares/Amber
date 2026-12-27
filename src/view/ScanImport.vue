<script setup lang="ts">
import { ref } from "vue";
import { nodeApi } from "@/api";
import type { CreateNodeQuery, ScanResult } from "@/types";

// ============ 表单状态 ============

// 直接使用后端的 CreateNodeQuery 类型
const form = ref<CreateNodeQuery>({
  name: "",
  path: [],
  file_type: [],
  file_size: 0,
});

const extInput = ref("");
const pathInput = ref("");

// ============ 后缀预设 ============

const presets = [
  { label: "书籍", types: ["epub", "pdf", "mobi", "azw3", "txt"] },
  { label: "视频", types: ["mp4", "mkv", "avi", "mov", "webm"] },
  { label: "音频", types: ["mp3", "flac", "wav", "aac", "ogg"] },
  { label: "图片", types: ["jpg", "jpeg", "png", "gif", "webp"] },
];

function isPresetSelected(p: { types: string[] }) {
  return p.types.every((t) => form.value.file_type.includes(t));
}

function togglePreset(p: { label: string; types: string[] }) {
  if (isPresetSelected(p)) {
    form.value.file_type = form.value.file_type.filter(
      (t) => !p.types.includes(t),
    );
  } else {
    const ok = confirm(
      `${p.label} 类型包含以下后缀：\n\n${p.types.join(", ")}\n\n是否全部添加？`,
    );
    if (!ok) return;
    for (const t of p.types) {
      if (!form.value.file_type.includes(t)) {
        form.value.file_type.push(t);
      }
    }
  }
}

// ============ 后缀操作 ============

function addExt() {
  const v = extInput.value.trim().replace(/^\./, "");
  if (!v) return;
  if (!form.value.file_type.includes(v)) {
    form.value.file_type.push(v);
  }
  extInput.value = "";
}

function removeExt(i: number) {
  form.value.file_type.splice(i, 1);
}

// ============ 路径操作 ============

function addPath() {
  const v = pathInput.value.trim();
  if (!v) return;
  if (!form.value.path.includes(v)) {
    form.value.path.push(v);
  }
  pathInput.value = "";
}

function removePath(i: number) {
  form.value.path.splice(i, 1);
}

// ============ 执行扫描 ============

const scanResult = ref<ScanResult | null>(null);
const error = ref<string | null>(null);
const loading = ref(false);

async function scan() {
  error.value = null;
  scanResult.value = null;
  loading.value = true;

  try {
    // ✅ 走 api 层，参数名是 q (CreateNodeQuery)
    const result = await nodeApi.uploadNode(form.value);
    scanResult.value = result;
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <main style="padding: 20px; font-family: sans-serif">
    <h1>扫描文件生成 Node</h1>

    <div
      style="display: flex; flex-direction: column; gap: 8px; max-width: 600px"
    >
      <label>
        Name
        <input v-model="form.name" placeholder="节点名称（或仓库名称）" />
      </label>

      <!-- 路径 -->
      <label>
        Path
        <input
          v-model="pathInput"
          placeholder="输入文件夹路径，按回车添加"
          @keyup.enter="addPath"
        />
        <button type="button" @click="addPath">+</button>
      </label>

      <div
        v-if="form.path.length"
        style="display: flex; flex-wrap: wrap; gap: 6px"
      >
        <span
          v-for="(p, i) in form.path"
          :key="i"
          style="border: 1px solid #ccc; padding: 2px 6px"
        >
          {{ p }}
          <button type="button" @click="removePath(i)" style="margin-left: 4px">
            ×
          </button>
        </span>
      </div>

      <!-- 后缀 -->
      <label>
        File Type（后缀，比如 txt）
        <input v-model="extInput" placeholder="后缀" @keyup.enter="addExt" />
        <button type="button" @click="addExt">+</button>
      </label>

      <!-- 预设类型组 -->
      <div style="display: flex; flex-wrap: wrap; gap: 6px">
        <button
          v-for="p in presets"
          :key="p.label"
          type="button"
          @click="togglePreset(p)"
          :style="{
            border: isPresetSelected(p)
              ? '2px solid #396cd8'
              : '1px solid #ccc',
            background: isPresetSelected(p) ? '#e8f0ff' : 'transparent',
          }"
        >
          {{ p.label }}
        </button>
      </div>

      <!-- 已添加的后缀列表 -->
      <div
        v-if="form.file_type.length"
        style="display: flex; flex-wrap: wrap; gap: 6px"
      >
        <span
          v-for="(ext, i) in form.file_type"
          :key="i"
          style="border: 1px solid #ccc; padding: 2px 6px"
        >
          {{ ext }}
          <button type="button" @click="removeExt(i)" style="margin-left: 4px">
            ×
          </button>
        </span>
      </div>

      <label>
        File Size (KB)
        <input
          v-model.number="form.file_size"
          type="number"
          min="0"
          placeholder="0 表示不筛选"
        />
      </label>

      <button @click="scan" :disabled="loading">
        {{ loading ? "扫描中..." : "开始扫描" }}
      </button>
    </div>

    <p v-if="error" style="color: red">错误：{{ error }}</p>

    <!-- ✅ 显示后端的 ScanResult 结构 -->
    <div
      v-if="scanResult"
      style="
        margin-top: 20px;
        padding: 12px;
        border: 1px solid #ccc;
        background: #f9f9f9;
      "
    >
      <h3>扫描结果</h3>
      <ul>
        <li>
          共扫描文件：<strong>{{ scanResult.scanned }}</strong> 个
        </li>
        <li>
          成功导入：<strong>{{ scanResult.inserted }}</strong> 个
        </li>
        <li>
          跳过（已存在）：<strong>{{ scanResult.skipped }}</strong> 个
        </li>
      </ul>
    </div>
  </main>
</template>
