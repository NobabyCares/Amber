<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { Collection, Document, Search } from "@element-plus/icons-vue";
import { nodeApi, noteApi } from "@/api";
import { formatTime } from "@/composables/format";
import type { Node, Note } from "@/types";

const router = useRouter();
const query = ref("");
const nodes = ref<Node[]>([]);
const notes = ref<Note[]>([]);
const loading = ref(false);
const error = ref("");
let timer: number | null = null;

const hasResults = computed(() => nodes.value.length + notes.value.length > 0);

async function doSearch() {
  const keyword = query.value.trim();
  error.value = "";
  if (!keyword) {
    nodes.value = [];
    notes.value = [];
    return;
  }
  loading.value = true;
  try {
    const [nodeRows, noteRows] = await Promise.all([
      nodeApi.searchNodes({ keyword, limit: 30 }),
      noteApi.searchNotes({ name: keyword, limit: 30 }),
    ]);
    nodes.value = nodeRows;
    notes.value = noteRows;
  } catch (e) {
    error.value = String(e);
    nodes.value = [];
    notes.value = [];
  } finally {
    loading.value = false;
  }
}

watch(query, () => {
  if (timer) window.clearTimeout(timer);
  timer = window.setTimeout(() => void doSearch(), 300);
});

onMounted(() => {
  // 从其他页面 Ctrl/⌘+K 进入时自动聚焦
  requestAnimationFrame(() => {
    const input = document.querySelector<HTMLInputElement>(".search-input input");
    input?.focus();
  });
});

onBeforeUnmount(() => {
  if (timer) window.clearTimeout(timer);
});

function goNode(node: Node) {
  router.push(`/library/${node.id}`);
}
function goNote(note: Note) {
  router.push(`/notes/${note.id}`);
}
</script>

<template>
  <div class="search-view">
    <div class="page-header">
      <h1>搜索</h1>
      <span class="muted hint">Ctrl / ⌘ + K 可随时回到这里</span>
    </div>

    <div class="search-body">
      <el-input
        v-model="query"
        class="search-input"
        size="large"
        placeholder="搜索书名、路径或笔记标题…"
        :prefix-icon="Search"
        clearable
      />

      <div v-if="loading" class="search-state">
        <el-skeleton :rows="4" animated />
      </div>
      <div v-else-if="error" class="empty-state">
        <p>{{ error }}</p>
        <el-button size="small" @click="doSearch">重试</el-button>
      </div>
      <div v-else-if="!query.trim()" class="empty-state">
        <el-icon><Search /></el-icon>
        <p>输入关键字，同时搜索资料和笔记</p>
      </div>
      <div v-else-if="!hasResults" class="empty-state">
        <el-icon><Search /></el-icon>
        <p>没有找到与“{{ query.trim() }}”相关的内容</p>
      </div>
      <template v-else>
        <section v-if="nodes.length" class="group">
          <h2 class="section-title">资料（{{ nodes.length }}）</h2>
          <button
            v-for="node in nodes"
            :key="node.id"
            type="button"
            class="result-item"
            @click="goNode(node)"
          >
            <el-icon><Collection /></el-icon>
            <div class="result-main">
              <div class="result-name ellipsis">{{ node.name }}</div>
              <div class="result-sub ellipsis">{{ node.path }}</div>
            </div>
            <span class="result-time">{{ formatTime(node.create_time) }}</span>
          </button>
        </section>
        <section v-if="notes.length" class="group">
          <h2 class="section-title">笔记（{{ notes.length }}）</h2>
          <button
            v-for="note in notes"
            :key="note.id"
            type="button"
            class="result-item"
            @click="goNote(note)"
          >
            <el-icon><Document /></el-icon>
            <div class="result-main">
              <div class="result-name ellipsis">{{ note.name }}</div>
              <div class="result-sub ellipsis">
                更新于 {{ formatTime(note.update_time) }}
              </div>
            </div>
          </button>
        </section>
      </template>
    </div>
  </div>
</template>

<style scoped>
.search-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.hint {
  font-size: 12px;
}
.search-body {
  flex: 1;
  overflow-y: auto;
  padding: 28px 24px;
  width: 100%;
  max-width: 760px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 20px;
}
.search-state {
  width: 100%;
}
.group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.result-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  color: var(--text);
  text-align: left;
  cursor: pointer;
  box-shadow: var(--shadow-sm);
  transition: border-color 0.12s, background-color 0.12s;
}
.result-item:hover {
  border-color: var(--primary);
  background: var(--bg-subtle);
}
.result-main {
  flex: 1;
  min-width: 0;
}
.result-name {
  font-size: 14px;
  font-weight: 500;
}
.result-sub {
  font-size: 12px;
  color: var(--text-muted);
  margin-top: 2px;
}
.result-time {
  font-size: 12px;
  color: var(--text-muted);
  flex-shrink: 0;
}
</style>
