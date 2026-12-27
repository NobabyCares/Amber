<script setup lang="ts">
import { ref, watch, computed } from "vue";
import DOMPurify from "dompurify";
import { pluginApi } from "@/api";
import { NodeViewWrapper } from "@tiptap/vue-3";

const props = defineProps<{
  node: any;
  selected: boolean;
  deleteNode: () => void;
  updateAttributes: (attrs: Record<string, any>) => void;
}>();

const rawHtml = ref("<span>加载中...</span>");
const kind = computed(() => props.node.attrs.kind);
const content = computed(() => props.node.attrs.content);

// 控制视图模式 (both | data | wasm)
const viewMode = ref<"both" | "data" | "wasm">("both");

// 用于左侧 textarea 的数据
const tempData = ref(content.value);
watch(content, (newVal) => {
  tempData.value = newVal;
});

// 监听数据变化，去请求 Wasm
watch(
  content,
  async () => {
    try {
      const html = await pluginApi.dispatchDynamicTag({
        kind: kind.value,
        content: content.value,
      });
      rawHtml.value = DOMPurify.sanitize(html, {
        ALLOWED_TAGS: [
          "span",
          "div",
          "p",
          "b",
          "i",
          "strong",
          "em",
          "br",
          "button",
          "a",
          "code",
          "pre",
          "ul",
          "ol",
          "li",
        ],
        ALLOWED_ATTR: ["class", "data-action", "href", "title"],
      });
    } catch (e) {
      rawHtml.value = `<span style="color:red">加载失败</span>`;
    }
  },
  { immediate: true },
);

// 防抖更新节点数据
let debounceTimer: number | null = null;
function handleDataChange() {
  if (debounceTimer) clearTimeout(debounceTimer);
  debounceTimer = window.setTimeout(() => {
    props.updateAttributes({ content: tempData.value });
  }, 500);
}
</script>

<template>
  <NodeViewWrapper as="div" class="plugin-wrapper">
    <div class="plugin-node-container" :class="{ 'is-selected': selected }">
      <!-- 悬浮工具栏 -->
      <div class="plugin-toolbar" v-if="selected" contenteditable="false">
        <span class="tag-name">{{ kind }}</span>
        <div class="toolbar-actions">
          <button
            @click="viewMode = viewMode === 'data' ? 'both' : 'data'"
            class="action-btn"
          >
            {{ viewMode === "data" ? "↩️ 退出" : "🔍 放大 Data" }}
          </button>
          <button
            @click="viewMode = viewMode === 'wasm' ? 'both' : 'wasm'"
            class="action-btn"
          >
            {{ viewMode === "wasm" ? "↩️ 退出" : "🔍 放大 Wasm" }}
          </button>
          <button @click="deleteNode" class="action-btn danger">🗑️ 删除</button>
        </div>
      </div>

      <!-- 核心区域：左右分栏 -->
      <div class="plugin-split-layout" :class="`mode-${viewMode}`">
        <!-- 左边：Data 数据区 -->
        <div
          class="plugin-pane data-pane"
          v-show="viewMode === 'both' || viewMode === 'data'"
        >
          <div class="pane-header">📝 数据源 (Data)</div>
          <textarea
            v-model="tempData"
            @input="handleDataChange"
            class="data-textarea"
            placeholder="在此输入内容..."
            spellcheck="false"
          ></textarea>
        </div>

        <!-- 中间的分隔线 -->
        <div class="pane-divider" v-if="viewMode === 'both'"></div>

        <!-- 右边：Wasm 渲染区 -->
        <div
          class="plugin-pane wasm-pane"
          v-show="viewMode === 'both' || viewMode === 'wasm'"
        >
          <div class="pane-header">✨ 渲染结果 (Wasm)</div>
          <div class="plugin-render-content" v-html="rawHtml"></div>
        </div>
      </div>
    </div>
  </NodeViewWrapper>
</template>

<style scoped>
/* ====== 外层容器 ====== */
.plugin-wrapper {
  padding: 12px 0;
  margin: 0;
}

.plugin-node-container {
  position: relative;
  background: #ffffff;
  border: 1px solid #e2e8f0;
  border-radius: 8px;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.05);
  transition: all 0.2s ease;
}

.plugin-node-container.is-selected {
  border-color: #3b82f6;
  box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.15);
}

/* ====== 悬浮工具栏 ====== */
.plugin-toolbar {
  position: absolute;
  top: -18px;
  right: 16px;
  background: #ffffff;
  border: 1px solid #e2e8f0;
  border-radius: 6px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 4px 12px;
  font-size: 12px;
  box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.1);
  z-index: 10;
}

.tag-name {
  color: #3b82f6;
  font-weight: 600;
  background: #eff6ff;
  padding: 2px 6px;
  border-radius: 4px;
  font-size: 11px;
  letter-spacing: 0.5px;
}

.toolbar-actions {
  display: flex;
  gap: 8px;
  border-left: 1px solid #e2e8f0;
  padding-left: 12px;
}

.action-btn {
  cursor: pointer;
  border: none;
  background: transparent;
  color: #64748b;
  font-size: 12px;
  padding: 2px 4px;
  border-radius: 4px;
  transition: all 0.2s;
}
.action-btn:hover {
  color: #0f172a;
  background: #f1f5f9;
}
.action-btn.danger:hover {
  color: #ef4444;
  background: #fef2f2;
}

/* ====== 双屏布局 ====== */
.plugin-split-layout {
  display: flex;
  /* 核心：只限制最大高度，不限制最小高度，让内容撑开 */
  max-height: 450px;
  align-items: stretch;
  background: #fafafa;
  border-bottom-left-radius: 8px;
  border-bottom-right-radius: 8px;
  overflow: hidden;
}

/* 放大单屏模式：强制占满 100% */
.plugin-split-layout.mode-data .plugin-pane,
.plugin-split-layout.mode-wasm .plugin-pane {
  width: 100%;
}

/* ====== 面板通用样式 ====== */
.plugin-pane {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.pane-header {
  font-size: 11px;
  font-weight: 600;
  color: #64748b;
  padding: 8px 16px;
  background: #f8fafc;
  border-bottom: 1px solid #e2e8f0;
  letter-spacing: 0.5px;
  user-select: none;
  flex-shrink: 0;
}

/* ====== 左侧：数据源 ====== */
.data-pane {
  background: #ffffff;
}

/* ★ 核心：让 textarea 变成类似 div 的自适应块 */
.data-textarea {
  flex: 1;
  width: 100%;
  /* 使用 field-sizing 现代属性，配合 min-height 兜底 */
  field-sizing: content;
  min-height: 120px;
  max-height: 100%;
  border: none;
  outline: none;
  padding: 16px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 13px;
  line-height: 1.6;
  color: #334155;
  background: transparent;
  resize: none;
  overflow-y: auto;
  box-sizing: border-box;
}

.data-textarea::placeholder {
  color: #94a3b8;
}

/* ====== 中间分隔线 ====== */
.pane-divider {
  width: 1px;
  background: #e2e8f0;
  position: relative;
}
.pane-divider::after {
  content: "";
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: 4px;
  height: 32px;
  background: #cbd5e1;
  border-radius: 4px;
}

/* ====== 右侧：渲染区 ====== */
.wasm-pane {
  background: #f8fafc;
}

.plugin-render-content {
  flex: 1;
  padding: 16px;
  font-size: 14px;
  line-height: 1.6;
  color: #1e293b;
  overflow-y: auto;
  min-height: 120px;
}

/* 美化右侧内部的常用标签 (预格式化文本) */
.plugin-render-content :deep(pre) {
  background: #ffffff;
  border: 1px solid #e2e8f0;
  padding: 12px;
  border-radius: 6px;
  font-size: 13px;
  white-space: pre-wrap;
  word-break: break-all;
  margin: 0;
}
</style>
