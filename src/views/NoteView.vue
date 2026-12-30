<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { ElMessage } from "element-plus";
import { Document, Plus } from "@element-plus/icons-vue";
import { noteApi } from "@/api";
import { useNoteStore } from "@/stores/note";
import { useUiStore } from "@/stores/ui";
import { formatTime } from "@/composables/format";
import NoteEditor from "@/components/note/NoteEditor.vue";
import type { Note } from "@/types";

const route = useRoute();
const router = useRouter();
const noteStore = useNoteStore();
const ui = useUiStore();

const notes = ref<Note[]>([]);
const loading = ref(false);
const error = ref("");
const creating = ref(false);

const noteId = computed<number | null>(() => {
  const raw = route.params.id;
  const value = Array.isArray(raw) ? raw[0] : raw;
  const id = Number(value);
  return Number.isFinite(id) && id > 0 ? id : null;
});

async function loadNotes() {
  loading.value = true;
  error.value = "";
  try {
    notes.value = await noteApi.searchNotes({
      limit: 200,
      order_by: "-update_time",
    });
  } catch (e) {
    error.value = String(e);
    notes.value = [];
  } finally {
    loading.value = false;
  }
}

async function createStandalone() {
  if (!ui.noteRoot) {
    ElMessage.warning("请先在设置中设置笔记根目录");
    router.push("/settings");
    return;
  }
  if (creating.value) return;
  creating.value = true;
  try {
    const id = await noteStore.createNote("未命名笔记");
    router.push(`/notes/${id}`);
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    creating.value = false;
  }
}

watch(noteId, (id) => {
  if (!id) void loadNotes();
});
onMounted(() => {
  if (!noteId.value) void loadNotes();
});
</script>

<template>
  <NoteEditor
    v-if="noteId"
    :key="noteId"
    :note-id="noteId"
    @back="router.push('/notes')"
  />

  <div v-else class="notes-list-view">
    <div class="page-header">
      <h1>笔记</h1>
      <span class="spacer" />
      <el-button type="primary" :icon="Plus" :loading="creating" @click="createStandalone">
        新建笔记
      </el-button>
    </div>
    <div class="notes-body">
      <el-skeleton v-if="loading" :rows="6" animated />
      <div v-else-if="error" class="empty-state">
        <p>{{ error }}</p>
        <el-button size="small" @click="loadNotes">重试</el-button>
      </div>
      <div v-else-if="!notes.length" class="empty-state">
        <el-icon><Document /></el-icon>
        <p>还没有笔记，可以在书籍详情里写笔记，也可以新建独立笔记</p>
        <el-button type="primary" size="small" :icon="Plus" @click="createStandalone">
          新建笔记
        </el-button>
      </div>
      <div v-else class="note-list">
        <button
          v-for="note in notes"
          :key="note.id"
          type="button"
          class="note-item"
          @click="router.push(`/notes/${note.id}`)"
        >
          <el-icon><Document /></el-icon>
          <div class="note-main">
            <div class="note-name ellipsis">{{ note.name }}</div>
            <div class="note-sub">更新于 {{ formatTime(note.update_time) }}</div>
          </div>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.notes-list-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.notes-body {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
  width: 100%;
  max-width: 760px;
  margin: 0 auto;
}
.note-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.note-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  color: var(--text);
  text-align: left;
  cursor: pointer;
  box-shadow: var(--shadow-sm);
  transition: border-color 0.12s, background-color 0.12s;
}
.note-item:hover {
  border-color: var(--primary);
  background: var(--bg-subtle);
}
.note-main {
  flex: 1;
  min-width: 0;
}
.note-name {
  font-size: 14px;
  font-weight: 500;
}
.note-sub {
  margin-top: 2px;
  font-size: 12px;
  color: var(--text-muted);
}
</style>
