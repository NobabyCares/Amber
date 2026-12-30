<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { Cpu, Refresh } from "@element-plus/icons-vue";
import { usePluginStore } from "@/stores/plugin";

const route = useRoute();
const pluginStore = usePluginStore();

const loading = ref(false);
const url = ref("");
const error = ref("");
const frameKey = ref(0);
let requestId = 0;
let mounted = false;

const kind = computed(() => {
  const raw = route.params.kind;
  const value = Array.isArray(raw) ? raw[0] : raw;
  return typeof value === "string" ? value : "";
});

const index = computed<number | null>(() => {
  const raw = route.params.index;
  const value = Number(Array.isArray(raw) ? raw[0] : raw);
  return Number.isInteger(value) && value > 0 ? value : null;
});

const plugin = computed(
  () =>
    pluginStore.plugins.find(
      (item) => item.index === index.value && item.kind === kind.value,
    ) ?? null,
);

const title = computed(
  () => plugin.value?.manifest?.name || kind.value || "插件 UI",
);

const unavailableError = computed(() => {
  if (!pluginStore.loaded) return "";
  if (!kind.value || index.value === null) return "插件 UI 地址无效";
  if (!plugin.value) {
    return `未找到插件：${kind.value} #${index.value}`;
  }
  if (!plugin.value.valid) {
    return `插件不可用${plugin.value.error ? `：${plugin.value.error}` : ""}`;
  }
  if (plugin.value.manifest?.ui !== true) {
    return "该插件未启用独立 UI";
  }
  return "";
});

const displayError = computed(() => unavailableError.value || error.value);

async function loadUrl() {
  const current = ++requestId;
  loading.value = true;
  error.value = "";
  url.value = "";
  if (!kind.value || index.value === null) {
    loading.value = false;
    error.value = "插件 UI 地址无效";
    return;
  }
  try {
    const nextUrl = await pluginStore.getUiUrl(kind.value, index.value);
    if (!mounted || current !== requestId) return;
    url.value = nextUrl;
    frameKey.value += 1;
  } catch (e) {
    if (!mounted || current !== requestId) return;
    error.value = String(e);
  } finally {
    if (mounted && current === requestId) loading.value = false;
  }
}

function reload() {
  if (loading.value) return;
  if (displayError.value || !url.value) {
    void loadUrl();
    return;
  }
  frameKey.value += 1;
}

watch(
  [kind, index],
  () => {
    void loadUrl();
  },
);

onMounted(() => {
  mounted = true;
  pluginStore.load().catch(() => {
    /* 错误已写入 store，同时由 loadUrl 展示具体 UI 错误 */
  });
  void loadUrl();
});

onBeforeUnmount(() => {
  mounted = false;
  requestId += 1;
});
</script>

<template>
  <div class="plugin-ui-view">
    <div class="page-header">
      <el-icon :size="18" class="ui-icon"><Cpu /></el-icon>
      <h1>{{ title }}</h1>
      <span v-if="index !== null" class="ui-index">#{{ index }}</span>
      <span class="spacer" />
      <el-button
        :icon="Refresh"
        :loading="loading"
        :disabled="!kind || index === null"
        @click="reload"
      >
        重新加载
      </el-button>
    </div>

    <div class="plugin-ui-body">
      <div v-if="loading" class="ui-state">正在加载插件 UI…</div>
      <div v-else-if="displayError" class="ui-state error" role="alert">
        <p>{{ displayError }}</p>
        <el-button size="small" @click="reload">重试</el-button>
      </div>
      <!-- 独立插件 UI：不向笔记编辑器和父页面暴露通信接口 -->
      <iframe
        v-else-if="url"
        :key="frameKey"
        :src="url"
        class="ui-frame"
        sandbox="allow-scripts allow-same-origin allow-forms allow-modals"
        :title="`${title} UI`"
      />
    </div>
  </div>
</template>

<style scoped>
.plugin-ui-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
  background: var(--bg-app);
}
.ui-icon {
  color: var(--primary);
}
.ui-index {
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 12px;
}
.plugin-ui-body {
  flex: 1;
  min-height: 0;
  margin: 16px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}
.ui-state {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 24px;
  color: var(--text-muted);
  font-size: 13px;
  text-align: center;
}
.ui-state.error {
  color: var(--danger);
}
.ui-state p {
  margin: 0;
  max-width: 640px;
  word-break: break-word;
}
.ui-frame {
  width: 100%;
  flex: 1;
  min-height: 0;
  border: none;
  display: block;
  background: #ffffff;
}
@media (max-width: 899px) {
  .plugin-ui-body {
    margin: 10px;
  }
}
</style>
