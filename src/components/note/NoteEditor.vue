<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { ElMessage } from "element-plus";
import { ArrowLeft, DocumentCopy } from "@element-plus/icons-vue";
import { EditorContent, useEditor } from "@tiptap/vue-3";
import type { JSONContent } from "@tiptap/core";
import { noteApi } from "@/api";
import { useNoteStore } from "@/stores/note";
import { usePluginStore } from "@/stores/plugin";
import { useUiStore } from "@/stores/ui";
import { createNoteExtensions } from "@/markdown/extensions";
import {
  isTiptapJsonDocument,
  markdownToTiptapJson,
  tiptapJsonToMarkdown,
} from "@/markdown/converter";
import { pluginKindSpecs } from "@/plugins/pluginRegistry";
import type { Note } from "@/types";

const props = defineProps<{ noteId: number }>();
const emit = defineEmits<{ back: [] }>();

const router = useRouter();
const noteStore = useNoteStore();
const pluginStore = usePluginStore();
const ui = useUiStore();

const meta = ref<Note | null>(null);
const title = ref("");
const loading = ref(true);
const error = ref("");
const ready = ref(false);

let saveTimer: number | null = null;
let saving = false;
let pendingSave = false;
let dirty = false;

const pluginSpecs = computed(() => pluginKindSpecs(pluginStore.plugins));

const editor = useEditor({
  extensions: createNoteExtensions({
    getPluginSpecs: () => pluginSpecs.value,
  }),
  content: "",
  editorProps: {
    attributes: { class: "tiptap-note", spellcheck: "false" },
  },
  onUpdate: () => {
    if (!ready.value) return;
    markDirty();
  },
});

const statusText = computed(() => {
  switch (noteStore.saveStatus) {
    case "dirty":
      return "未保存";
    case "saving":
      return "保存中…";
    case "saved":
      return "已保存";
    case "error":
      return "保存失败";
    default:
      return "";
  }
});

function waitForEditor(): Promise<void> {
  return new Promise((resolve) => {
    if (editor.value) {
      resolve();
      return;
    }
    const stop = watch(editor, (value) => {
      if (value) {
        stop();
        resolve();
      }
    });
  });
}

function markDirty() {
  dirty = true;
  noteStore.saveStatus = "dirty";
  scheduleSave();
}

function scheduleSave() {
  if (saveTimer) window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    saveTimer = null;
    void doSave();
  }, 800);
}

async function doSave() {
  if (!meta.value || !editor.value) return;
  if (saving) {
    pendingSave = true;
    return;
  }
  saving = true;
  dirty = false;
  const noteId = props.noteId;
  const name = title.value.trim() || meta.value.name;
  const content = JSON.stringify(editor.value.getJSON());
  try {
    await noteStore.save(noteId, name, content, {
      path: meta.value.path,
      author: meta.value.author,
    });
    if (meta.value && meta.value.id === noteId) meta.value.name = name;
  } catch (e) {
    ElMessage.error(`保存失败：${String(e)}`);
  } finally {
    saving = false;
    if (pendingSave || dirty) {
      pendingSave = false;
      scheduleSave();
    }
  }
}

function flush() {
  if (saveTimer) {
    window.clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (dirty) void doSave();
}

function onTitleInput() {
  markDirty();
}

function normalizeTags() {
  if (!ready.value || !editor.value) return;
  editor.value.commands.normalizePluginTags();
}

function parseStoredContent(raw: string): JSONContent | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (isTiptapJsonDocument(parsed)) return parsed;
    if (typeof parsed === "string") {
      return markdownToTiptapJson(parsed, { pluginSpecs: pluginSpecs.value });
    }
    // 非 Tiptap JSON 的历史内容按 Markdown 兼容处理
    return markdownToTiptapJson(trimmed, { pluginSpecs: pluginSpecs.value });
  } catch {
    return markdownToTiptapJson(trimmed, { pluginSpecs: pluginSpecs.value });
  }
}

async function load(id: number) {
  loading.value = true;
  error.value = "";
  ready.value = false;
  dirty = false;
  if (saveTimer) {
    window.clearTimeout(saveTimer);
    saveTimer = null;
  }
  try {
    const note = await noteStore.findNote(id);
    if (!note) throw new Error("笔记不存在或已被删除");
    meta.value = note;
    title.value = note.name;

    const data = await noteApi.loadNote({ id, name: note.name });
    const doc = parseStoredContent(data.content ?? "");

    await waitForEditor();
    if (doc !== null) {
      editor.value?.commands.setContent(doc, { emitUpdate: false });
    } else {
      editor.value?.commands.clearContent(false);
    }
    noteStore.saveStatus = "idle";
    ready.value = true;
    normalizeTags();
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
}

async function copyMarkdown() {
  if (!editor.value) return;
  try {
    const markdown = tiptapJsonToMarkdown(editor.value.getJSON());
    await navigator.clipboard.writeText(markdown);
    ElMessage.success("已复制 Markdown");
  } catch (e) {
    ElMessage.error(`复制 Markdown 失败：${String(e)}`);
  }
}

onMounted(() => {
  void load(props.noteId);
  pluginStore.load().catch(() => {
    /* 错误已写入 store，插件页会展示 */
  });
});

watch(
  () => props.noteId,
  (id) => {
    flush();
    void load(id);
  },
);

watch(pluginSpecs, () => {
  normalizeTags();
});

onBeforeUnmount(() => {
  ready.value = false;
  flush();
});

function run(command: () => void) {
  command();
}
</script>

<template>
  <div class="note-editor-view">
    <div class="note-editor-main">
      <div class="editor-head">
        <el-button text :icon="ArrowLeft" @click="emit('back')">笔记列表</el-button>
        <el-input
          v-model="title"
          class="title-input"
          placeholder="笔记标题"
          :disabled="loading || !!error"
          @input="onTitleInput"
        />
        <span class="save-status" :class="noteStore.saveStatus">{{ statusText }}</span>
      </div>

      <div v-if="editor && !error" class="toolbar" role="toolbar" aria-label="格式工具栏">
        <button
          type="button"
          :class="{ on: editor.isActive('heading', { level: 1 }) }"
          title="一级标题"
          @click="run(() => editor?.chain().focus().toggleHeading({ level: 1 }).run())"
        >
          H1
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('heading', { level: 2 }) }"
          title="二级标题"
          @click="run(() => editor?.chain().focus().toggleHeading({ level: 2 }).run())"
        >
          H2
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('heading', { level: 3 }) }"
          title="三级标题"
          @click="run(() => editor?.chain().focus().toggleHeading({ level: 3 }).run())"
        >
          H3
        </button>
        <span class="divider" />
        <button
          type="button"
          :class="{ on: editor.isActive('bold') }"
          title="加粗 Ctrl/⌘+B"
          @click="run(() => editor?.chain().focus().toggleBold().run())"
        >
          <strong>B</strong>
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('italic') }"
          title="斜体 Ctrl/⌘+I"
          @click="run(() => editor?.chain().focus().toggleItalic().run())"
        >
          <em>I</em>
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('strike') }"
          title="删除线"
          @click="run(() => editor?.chain().focus().toggleStrike().run())"
        >
          <s>S</s>
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('code') }"
          title="行内代码"
          @click="run(() => editor?.chain().focus().toggleCode().run())"
        >
          ``
        </button>
        <span class="divider" />
        <button
          type="button"
          :class="{ on: editor.isActive('bulletList') }"
          title="无序列表"
          @click="run(() => editor?.chain().focus().toggleBulletList().run())"
        >
          • 列表
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('orderedList') }"
          title="有序列表"
          @click="run(() => editor?.chain().focus().toggleOrderedList().run())"
        >
          1. 列表
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('taskList') }"
          title="任务列表"
          @click="run(() => editor?.chain().focus().toggleTaskList().run())"
        >
          ☑ 任务
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('blockquote') }"
          title="引用"
          @click="run(() => editor?.chain().focus().toggleBlockquote().run())"
        >
          ❝ 引用
        </button>
        <button
          type="button"
          :class="{ on: editor.isActive('codeBlock') }"
          title="代码块"
          @click="run(() => editor?.chain().focus().toggleCodeBlock().run())"
        >
          &lt;/&gt;
        </button>
        <button
          type="button"
          title="插入表格"
          @click="
            run(() =>
              editor
                ?.chain()
                .focus()
                .insertTable({ rows: 3, cols: 3, withHeaderRow: true })
                .run(),
            )
          "
        >
          表格
        </button>
        <span class="divider" />
        <button
          type="button"
          title="撤销 Ctrl/⌘+Z"
          @click="run(() => editor?.chain().focus().undo().run())"
        >
          ↶
        </button>
        <button
          type="button"
          title="重做 Ctrl/⌘+Shift+Z"
          @click="run(() => editor?.chain().focus().redo().run())"
        >
          ↷
        </button>
        <span class="spacer" />
        <button
          type="button"
          class="md-copy"
          title="复制当前笔记为 Markdown"
          @click="copyMarkdown"
        >
          <el-icon><DocumentCopy /></el-icon>
          Markdown
        </button>
      </div>

      <div class="editor-wrap">
        <div v-if="loading" class="empty-state">正在打开笔记…</div>
        <div v-else-if="error" class="empty-state">
          <p>{{ error }}</p>
          <el-button
            v-if="!ui.noteRoot || error.includes('笔记根目录')"
            type="primary"
            size="small"
            @click="router.push('/settings')"
          >
            去设置笔记根目录
          </el-button>
          <el-button size="small" @click="load(noteId)">重试</el-button>
        </div>
        <EditorContent v-show="!loading && !error" :editor="editor" class="editor-content" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.note-editor-view {
  display: flex;
  flex: 1;
  min-height: 0;
  min-width: 0;
  background: var(--bg-paper);
}
.note-editor-main {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
  background: var(--bg-paper);
}
.editor-head {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 52px;
  padding: 0 16px;
  background: var(--bg-surface);
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.title-input {
  flex: 1;
  max-width: 520px;
}
.title-input :deep(.el-input__wrapper) {
  box-shadow: none;
  background: transparent;
  padding-left: 0;
}
.title-input :deep(.el-input__inner) {
  font-size: 16px;
  font-weight: 600;
  color: var(--text);
}
.save-status {
  font-size: 12px;
  color: var(--text-muted);
  min-width: 56px;
  text-align: right;
}
.save-status.saved {
  color: var(--success);
}
.save-status.error {
  color: var(--danger);
}
.toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  padding: 6px 16px;
  background: var(--bg-surface);
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.toolbar button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 30px;
  height: 28px;
  padding: 0 8px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 13px;
  cursor: pointer;
}
.toolbar button:hover {
  background: var(--bg-hover);
  color: var(--text);
}
.toolbar button.on {
  background: var(--primary-soft);
  color: var(--primary);
}
.toolbar .divider {
  width: 1px;
  height: 18px;
  margin: 0 6px;
  background: var(--border);
}
.toolbar .spacer {
  flex: 1;
}
.toolbar .md-copy {
  font-size: 12px;
}
.editor-wrap {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
}
.editor-wrap > .empty-state {
  flex: 1;
}
.editor-content {
  flex: 1;
  display: flex;
  flex-direction: column;
}
.editor-content :deep(.ProseMirror) {
  flex: 1;
  min-height: 100%;
  max-width: 760px;
  width: 100%;
  margin: 0 auto;
  padding: 32px 28px 120px;
  outline: none;
  font-family: var(--font-reading);
  font-size: var(--reading-size);
  line-height: 1.75;
  color: var(--text);
  word-break: break-word;
}
.editor-content :deep(.ProseMirror h1) {
  font-size: 1.7em;
  margin: 1.3em 0 0.55em;
}
.editor-content :deep(.ProseMirror h2) {
  font-size: 1.4em;
  margin: 1.2em 0 0.5em;
}
.editor-content :deep(.ProseMirror h3) {
  font-size: 1.18em;
  margin: 1.1em 0 0.4em;
}
.editor-content :deep(.ProseMirror p) {
  margin: 0.6em 0;
}
.editor-content :deep(.ProseMirror ul),
.editor-content :deep(.ProseMirror ol) {
  padding-left: 1.5em;
}
.editor-content :deep(.ProseMirror ul[data-type="taskList"]) {
  list-style: none;
  padding-left: 0.25em;
}
.editor-content :deep(.ProseMirror ul[data-type="taskList"] li) {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}
.editor-content :deep(.ProseMirror ul[data-type="taskList"] li > label) {
  margin-top: 0.25em;
  user-select: none;
}
.editor-content :deep(.ProseMirror ul[data-type="taskList"] li > div) {
  flex: 1;
  min-width: 0;
}
.editor-content :deep(.ProseMirror blockquote) {
  margin: 0.8em 0;
  padding: 4px 16px;
  border-left: 3px solid var(--primary);
  color: var(--text-secondary);
  background: var(--bg-subtle);
}
.editor-content :deep(.ProseMirror pre) {
  padding: 12px 16px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  font-family: var(--font-mono);
  font-size: 0.88em;
  overflow-x: auto;
}
.editor-content :deep(.ProseMirror code) {
  font-family: var(--font-mono);
  font-size: 0.9em;
  background: var(--bg-subtle);
  padding: 1px 4px;
  border-radius: 4px;
}
.editor-content :deep(.ProseMirror pre code) {
  background: transparent;
  padding: 0;
}
.editor-content :deep(.ProseMirror img) {
  max-width: 100%;
  height: auto;
  border-radius: var(--radius-sm);
}
.editor-content :deep(.ProseMirror hr) {
  margin: 1.4em 0;
  border: none;
  border-top: 1px solid var(--border);
}
.editor-content :deep(.ProseMirror table) {
  width: 100%;
  margin: 1em 0;
  border-collapse: collapse;
  table-layout: fixed;
}
.editor-content :deep(.ProseMirror th),
.editor-content :deep(.ProseMirror td) {
  min-width: 80px;
  padding: 6px 10px;
  border: 1px solid var(--border);
  vertical-align: top;
  text-align: left;
}
.editor-content :deep(.ProseMirror th) {
  background: var(--bg-subtle);
  font-weight: 600;
}
.editor-content :deep(.ProseMirror p.is-editor-empty:first-child::before) {
  content: "开始写点什么…";
  color: var(--text-muted);
  float: left;
  height: 0;
  pointer-events: none;
}
</style>
