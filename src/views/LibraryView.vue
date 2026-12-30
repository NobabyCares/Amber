<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { ElMessage } from "element-plus";
import { Collection, Plus, Search } from "@element-plus/icons-vue";
import { useLibraryStore } from "@/stores/library";
import type { NodeOrder } from "@/stores/library";
import type { Node } from "@/types";
import { formatTime } from "@/composables/format";
import NodeDetail from "@/components/library/NodeDetail.vue";
import ScanImportDialog from "@/components/library/ScanImportDialog.vue";

const route = useRoute();
const router = useRouter();
const library = useLibraryStore();

const keyword = ref("");
const scanVisible = ref(false);
let keywordTimer: number | null = null;

const selectedId = computed<number | null>(() => {
  const raw = route.params.nodeId;
  const value = Array.isArray(raw) ? raw[0] : raw;
  const id = Number(value);
  return Number.isFinite(id) && id > 0 ? id : null;
});

const selectedNode = computed<Node | null>(
  () => library.nodes.find((n) => n.id === selectedId.value) ?? null,
);

const orderBy = computed<NodeOrder>({
  get: () => library.orderBy,
  set: (v) => {
    library.orderBy = v;
  },
});

const storeHouseId = computed<number | null>({
  get: () => library.storeHouseId,
  set: (v) => {
    library.storeHouseId = v ?? null;
  },
});

function selectNode(node: Node) {
  router.push(`/library/${node.id}`);
}

function onKeywordInput() {
  if (keywordTimer) window.clearTimeout(keywordTimer);
  keywordTimer = window.setTimeout(() => {
    library.keyword = keyword.value;
    void library.loadNodes();
  }, 300);
}

watch(
  () => [library.storeHouseId, library.orderBy],
  () => void library.loadNodes(),
);

onMounted(async () => {
  try {
    await Promise.all([library.loadStoreHouses(), library.loadNodes()]);
  } catch (e) {
    ElMessage.error(String(e));
  }
});

onBeforeUnmount(() => {
  if (keywordTimer) window.clearTimeout(keywordTimer);
});
</script>

<template>
  <div class="library" :class="{ 'has-selection': !!selectedNode }">
    <section class="pane pane-left list-pane">
      <div class="list-head">
        <div class="list-title">
          <h1>书库</h1>
          <el-button
            type="primary"
            size="small"
            :icon="Plus"
            @click="scanVisible = true"
          >
            扫描导入
          </el-button>
        </div>
        <el-input
          v-model="keyword"
          placeholder="搜索名称或路径"
          :prefix-icon="Search"
          clearable
          @input="onKeywordInput"
        />
        <div class="filters">
          <el-select
            v-model="storeHouseId"
            placeholder="全部仓库"
            clearable
            class="grow"
          >
            <el-option
              v-for="h in library.storeHouses"
              :key="h.id"
              :label="`${h.name}（${h.count}）`"
              :value="h.id"
            />
          </el-select>
          <el-select v-model="orderBy" class="order-select">
            <el-option label="最新导入" value="-create_time" />
            <el-option label="最早导入" value="create_time" />
            <el-option label="名称" value="name" />
          </el-select>
        </div>
      </div>

      <div class="pane-body node-list">
        <el-skeleton
          v-if="library.loadingNodes"
          :rows="6"
          animated
          class="skeleton"
        />
        <div v-else-if="library.error" class="empty-state">
          <el-icon><Collection /></el-icon>
          <p>{{ library.error }}</p>
          <el-button size="small" @click="library.loadNodes()">重试</el-button>
        </div>
        <div v-else-if="!library.nodes.length" class="empty-state">
          <el-icon><Collection /></el-icon>
          <p>还没有资料，扫描一个文件夹开始阅读吧</p>
          <el-button
            type="primary"
            size="small"
            :icon="Plus"
            @click="scanVisible = true"
          >
            扫描导入
          </el-button>
        </div>
        <button
          v-for="node in library.nodes"
          v-else
          :key="node.id"
          type="button"
          class="node-item"
          :class="{ active: node.id === selectedId }"
          @click="selectNode(node)"
        >
          <div class="node-item-top">
            <span class="node-name ellipsis" :title="node.name">{{ node.name }}</span>
            <span v-if="node.file_type" class="badge">{{ node.file_type }}</span>
          </div>
          <div class="node-path ellipsis" :title="node.path">{{ node.path }}</div>
          <div class="node-time">{{ formatTime(node.create_time) }}</div>
        </button>
      </div>
    </section>

    <section class="pane detail-pane">
      <NodeDetail
        v-if="selectedNode"
        :node="selectedNode"
        @back="router.push('/library')"
      />
      <div v-else class="empty-state">
        <el-icon><Collection /></el-icon>
        <p>从左侧选择一条资料查看详情</p>
      </div>
    </section>

    <ScanImportDialog v-model="scanVisible" />
  </div>
</template>

<style scoped>
.library {
  display: grid;
  grid-template-columns: var(--list-w) minmax(0, 1fr);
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
  padding: 14px 14px 12px;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}
.list-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.list-title h1 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
.filters {
  display: flex;
  gap: 8px;
}
.grow {
  flex: 1;
  min-width: 0;
}
.order-select {
  width: 118px;
  flex-shrink: 0;
}
.skeleton {
  padding: 14px;
}
.node-list {
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.node-item {
  display: flex;
  flex-direction: column;
  gap: 3px;
  width: 100%;
  padding: 9px 10px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: var(--text);
  transition: background-color 0.12s;
}
.node-item:hover {
  background: var(--bg-hover);
}
.node-item.active {
  background: var(--primary-soft);
}
.node-item-top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.node-name {
  flex: 1;
  font-size: 14px;
  font-weight: 500;
}
.node-item.active .node-name {
  color: var(--primary);
}
.badge {
  flex-shrink: 0;
  padding: 0 6px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  color: var(--text-muted);
  font-size: 11px;
  line-height: 18px;
  text-transform: uppercase;
}
.node-path {
  font-size: 12px;
  color: var(--text-muted);
}
.node-time {
  font-size: 12px;
  color: var(--text-muted);
}
.detail-pane {
  min-height: 0;
  min-width: 0;
}

@media (max-width: 1199px) {
  .library {
    grid-template-columns: 300px minmax(0, 1fr);
  }
}

@media (max-width: 899px) {
  .library {
    grid-template-columns: minmax(0, 1fr);
  }
  .library.has-selection .list-pane {
    display: none;
  }
  .library:not(.has-selection) .detail-pane {
    display: none;
  }
}
</style>
