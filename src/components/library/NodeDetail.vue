<script setup lang="ts">
import { ref, watch } from "vue";
import { useRouter } from "vue-router";
import { ElMessage } from "element-plus";
import {
  ArrowLeft,
  Document,
  DocumentAdd,
  FolderOpened,
} from "@element-plus/icons-vue";
import { noteApi, systemApi } from "@/api";
import { formatTime } from "@/composables/format";
import { useNoteStore } from "@/stores/note";
import { useUiStore } from "@/stores/ui";
import TagInput from "@/components/common/TagInput.vue";
import type { Node, Note } from "@/types";

const props = defineProps<{ node: Node }>();
const emit = defineEmits<{ back: [] }>();

const router = useRouter();
const noteStore = useNoteStore();
const ui = useUiStore();

const boundNote = ref<Note | null>(null);
const bindingSupported = ref(false);
const creatingNote = ref(false);

watch(
  () => props.node.id,
  async (id) => {
    boundNote.value = null;
    bindingSupported.value = false;
    try {
      boundNote.value = await noteApi.noteOfNode(id);
      bindingSupported.value = true;
    } catch {
      // 后端尚未注册绑定命令：按无绑定处理
      bindingSupported.value = false;
    }
  },
  { immediate: true },
);

async function openFile() {
  try {
    await systemApi.openLocalFile(props.node.path);
  } catch (e) {
    ElMessage.error(`打开文件失败：${String(e)}`);
  }
}

async function copyPath() {
  try {
    await navigator.clipboard.writeText(props.node.path);
    ElMessage.success("路径已复制");
  } catch (e) {
    ElMessage.error(String(e));
  }
}

async function openOrCreateNote() {
  if (!ui.noteRoot) {
    ElMessage.warning("请先在设置中设置笔记根目录");
    router.push("/settings");
    return;
  }
  if (boundNote.value) {
    router.push(`/notes/${boundNote.value.id}`);
    return;
  }
  if (creatingNote.value) return;
  creatingNote.value = true;
  try {
    const id = await noteStore.createNote(`${props.node.name} 笔记`);
    if (bindingSupported.value) {
      try {
        await noteApi.bindNoteToNode(id, props.node.id);
      } catch (e) {
        ElMessage.warning(`笔记已创建，但绑定失败：${String(e)}`);
      }
    } else {
      ElMessage.info("笔记已创建；绑定功能待后端补齐");
    }
    router.push(`/notes/${id}`);
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    creatingNote.value = false;
  }
}
</script>

<template>
  <div class="node-detail">
    <div class="detail-header">
      <el-button class="back-btn" text :icon="ArrowLeft" @click="emit('back')">
        返回
      </el-button>
      <div class="title-wrap">
        <h2 class="ellipsis" :title="node.name">{{ node.name }}</h2>
        <span v-if="node.file_type" class="type-badge">{{ node.file_type }}</span>
      </div>
      <div class="header-actions">
        <el-button :icon="FolderOpened" @click="openFile">打开文件</el-button>
        <el-button
          type="primary"
          :icon="boundNote ? Document : DocumentAdd"
          :loading="creatingNote"
          @click="openOrCreateNote"
        >
          {{ boundNote ? "打开笔记" : "写笔记" }}
        </el-button>
      </div>
    </div>

    <div class="detail-body">
      <section class="block">
        <h3 class="section-title">文件信息</h3>
        <dl class="meta">
          <div class="meta-row">
            <dt>路径</dt>
            <dd>
              <span class="path-text ellipsis" :title="node.path">{{ node.path }}</span>
              <el-button text size="small" @click="copyPath">复制</el-button>
            </dd>
          </div>
          <div class="meta-row">
            <dt>类型</dt>
            <dd>{{ node.file_type || "未知" }}</dd>
          </div>
          <div class="meta-row">
            <dt>添加时间</dt>
            <dd>{{ formatTime(node.create_time) }}</dd>
          </div>
          <div class="meta-row" v-if="node.description">
            <dt>备注</dt>
            <dd>{{ node.description }}</dd>
          </div>
        </dl>
      </section>

      <section class="block">
        <h3 class="section-title">标签</h3>
        <TagInput :identity-id="node.id" />
      </section>

      <section class="block">
        <h3 class="section-title">笔记</h3>
        <el-alert
          v-if="boundNote"
          type="success"
          :closable="false"
          show-icon
          :title="boundNote.name"
          :description="`最近更新：${formatTime(boundNote.update_time)}`"
        />
        <p v-else class="muted note-empty">
          这本资料还没有绑定笔记。
          <template v-if="!bindingSupported">（绑定命令待后端补齐，创建后可独立存在）</template>
        </p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.node-detail {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  background: var(--bg-surface);
}
.detail-header {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 20px;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.back-btn {
  display: none;
}
.title-wrap {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1;
  min-width: 0;
}
.title-wrap h2 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
.type-badge {
  flex-shrink: 0;
  padding: 1px 8px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  color: var(--text-secondary);
  font-size: 12px;
  text-transform: uppercase;
}
.header-actions {
  display: flex;
  gap: 8px;
  flex-shrink: 0;
}
.detail-body {
  flex: 1;
  overflow-y: auto;
  padding: 20px;
  display: flex;
  flex-direction: column;
  gap: 24px;
  max-width: 760px;
}
.block {
  min-width: 0;
}
.meta {
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.meta-row {
  display: grid;
  grid-template-columns: 76px minmax(0, 1fr);
  gap: 8px;
  align-items: center;
  font-size: 13px;
}
.meta-row dt {
  color: var(--text-muted);
}
.meta-row dd {
  margin: 0;
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  color: var(--text);
}
.path-text {
  flex: 1;
  color: var(--text-secondary);
}
.note-empty {
  margin: 0;
  font-size: 13px;
}

@media (max-width: 899px) {
  .back-btn {
    display: inline-flex;
  }
  .detail-header {
    padding: 10px 12px;
    flex-wrap: wrap;
  }
  .header-actions {
    width: 100%;
  }
}
</style>
