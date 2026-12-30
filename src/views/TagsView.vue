<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { ElMessage } from "element-plus";
import { Collection, Document, Plus, PriceTag, Search } from "@element-plus/icons-vue";
import { identityTagApi } from "@/api";
import { useTagStore } from "@/stores/tag";
import { formatTime } from "@/composables/format";
import type { TaggedIdentities } from "@/types";

const route = useRoute();
const router = useRouter();
const tagStore = useTagStore();

const keyword = ref("");
const newTagName = ref("");
const creating = ref(false);
const searching = ref(false);
const identities = ref<TaggedIdentities>({ node: [], note: [] });
const detailLoading = ref(false);
const detailError = ref("");
let keywordTimer: number | null = null;

const selectedId = computed<number | null>(() => {
  const raw = route.params.tagId;
  const value = Array.isArray(raw) ? raw[0] : raw;
  const id = Number(value);
  return Number.isFinite(id) && id > 0 ? id : null;
});

const selectedTag = computed(
  () => tagStore.tags.find((t) => t.id === selectedId.value) ?? null,
);

async function loadTagIdentities(tagId: number) {
  detailLoading.value = true;
  detailError.value = "";
  identities.value = { node: [], note: [] };
  try {
    const res = await identityTagApi.getIdentitiesOfTag({
      tag_id: tagId,
      limit: 200,
    });
    identities.value = {
      node: res.node ?? [],
      note: res.note ?? [],
    };
  } catch (e) {
    detailError.value = String(e);
  } finally {
    detailLoading.value = false;
  }
}

watch(
  selectedId,
  (id) => {
    if (id) void loadTagIdentities(id);
    else {
      identities.value = { node: [], note: [] };
      detailError.value = "";
    }
  },
  { immediate: true },
);

onMounted(async () => {
  try {
    await tagStore.loadTags();
  } catch (e) {
    ElMessage.error(String(e));
  }
});

onBeforeUnmount(() => {
  if (keywordTimer) window.clearTimeout(keywordTimer);
});

function onKeywordInput() {
  if (keywordTimer) window.clearTimeout(keywordTimer);
  keywordTimer = window.setTimeout(() => void doSearch(), 300);
}

async function doSearch() {
  searching.value = true;
  try {
    await tagStore.loadTags(keyword.value);
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    searching.value = false;
  }
}

async function createTag() {
  const name = newTagName.value.trim();
  if (!name || creating.value) return;
  creating.value = true;
  try {
    const tag = await tagStore.createTag(name);
    newTagName.value = "";
    await tagStore.loadTags(keyword.value);
    router.push(`/tags/${tag.id}`);
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    creating.value = false;
  }
}

function selectTag(id: number) {
  router.push(`/tags/${id}`);
}
</script>

<template>
  <div class="tags-view">
    <section class="pane pane-left list-pane">
      <div class="list-head">
        <h1>标签</h1>
        <el-input
          v-model="keyword"
          placeholder="搜索标签"
          :prefix-icon="Search"
          clearable
          @input="onKeywordInput"
        />
        <div class="create-row">
          <el-input
            v-model="newTagName"
            placeholder="新标签名"
            maxlength="40"
            @keydown.enter.prevent="createTag"
          />
          <el-button
            type="primary"
            :icon="Plus"
            :loading="creating"
            :disabled="!newTagName.trim()"
            @click="createTag"
          >
            新建
          </el-button>
        </div>
      </div>

      <div class="pane-body tag-list">
        <el-skeleton v-if="searching" :rows="5" animated class="skeleton" />
        <div v-else-if="!tagStore.tags.length" class="empty-state">
          <el-icon><PriceTag /></el-icon>
          <p>{{ keyword ? "没有匹配的标签" : "还没有标签，在上方新建一个" }}</p>
        </div>
        <button
          v-for="tag in tagStore.tags"
          v-else
          :key="tag.id"
          type="button"
          class="tag-item"
          :class="{ active: tag.id === selectedId }"
          @click="selectTag(tag.id)"
        >
          <el-icon :size="14"><PriceTag /></el-icon>
          <span class="ellipsis">{{ tag.name }}</span>
        </button>
      </div>
    </section>

    <section class="pane detail-pane">
      <template v-if="selectedTag || selectedId">
        <div class="detail-head">
          <h2 class="ellipsis">
            <el-icon><PriceTag /></el-icon>
            {{ selectedTag?.name ?? `#${selectedId}` }}
          </h2>
        </div>
        <div class="pane-body detail-body">
          <el-skeleton v-if="detailLoading" :rows="6" animated />
          <div v-else-if="detailError" class="empty-state">
            <p>{{ detailError }}</p>
            <el-button size="small" @click="selectedId && loadTagIdentities(selectedId)">
              重试
            </el-button>
          </div>
          <template v-else>
            <div
              v-if="!identities.node.length && !identities.note.length"
              class="empty-state"
            >
              <el-icon><PriceTag /></el-icon>
              <p>还没有资料或笔记使用这个标签</p>
            </div>
            <section v-if="identities.node.length" class="group">
              <h3 class="section-title">资料（{{ identities.node.length }}）</h3>
              <button
                v-for="node in identities.node"
                :key="node.id"
                type="button"
                class="result-item"
                @click="router.push(`/library/${node.id}`)"
              >
                <el-icon><Collection /></el-icon>
                <div class="result-main">
                  <div class="result-name ellipsis">{{ node.name }}</div>
                  <div class="result-sub ellipsis">{{ node.path }}</div>
                </div>
                <span class="result-time">{{ formatTime(node.create_time) }}</span>
              </button>
            </section>
            <section v-if="identities.note.length" class="group">
              <h3 class="section-title">笔记（{{ identities.note.length }}）</h3>
              <button
                v-for="note in identities.note"
                :key="note.id"
                type="button"
                class="result-item"
                @click="router.push(`/notes/${note.id}`)"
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
      </template>
      <div v-else class="empty-state">
        <el-icon><PriceTag /></el-icon>
        <p>选择左侧标签查看关联的资料和笔记</p>
      </div>
    </section>
  </div>
</template>

<style scoped>
.tags-view {
  display: grid;
  grid-template-columns: 300px minmax(0, 1fr);
  flex: 1;
  min-height: 0;
  min-width: 0;
  background: var(--bg-app);
}
.list-pane {
  min-height: 0;
}
.list-head {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.list-head h1 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
.create-row {
  display: flex;
  gap: 8px;
}
.skeleton {
  padding: 14px;
}
.tag-list {
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.tag-item {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  padding: 0 10px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text);
  font-size: 14px;
  text-align: left;
  cursor: pointer;
}
.tag-item:hover {
  background: var(--bg-hover);
}
.tag-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}
.detail-head {
  display: flex;
  align-items: center;
  min-height: 52px;
  padding: 0 20px;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.detail-head h2 {
  margin: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 16px;
  font-weight: 600;
}
.detail-body {
  padding: 20px;
  display: flex;
  flex-direction: column;
  gap: 24px;
  max-width: 760px;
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

@media (max-width: 899px) {
  .tags-view {
    grid-template-columns: 240px minmax(0, 1fr);
  }
  .detail-body {
    padding: 14px;
  }
}
</style>
