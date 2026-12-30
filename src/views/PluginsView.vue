<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { ElMessage } from "element-plus";
import {
  Download,
  Grid,
  Refresh,
  Upload,
  View,
  Warning,
} from "@element-plus/icons-vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import { usePluginStore } from "@/stores/plugin";
import type { PluginInfo } from "@/types";

const pluginStore = usePluginStore();

const previewVisible = ref(false);
const previewPlugin = ref<PluginInfo | null>(null);
const previewTitle = ref("");
const previewUrl = ref("");
const previewError = ref("");
const previewLoading = ref(false);
const previewFrameKey = ref(0);
let previewRequestId = 0;

const plugins = computed(() => pluginStore.plugins);
const validCount = computed(
  () => plugins.value.filter((plugin) => plugin.valid).length,
);
const hasWebviewWarning = computed(
  () =>
    pluginStore.webview2 !== null &&
    !pluginStore.webview2.sufficient &&
    pluginStore.webview2.version !== "n/a",
);

function pluginTitle(plugin: PluginInfo): string {
  return plugin.manifest?.name || plugin.kind;
}

function pluginMeta(plugin: PluginInfo): string {
  const manifest = plugin.manifest;
  if (!manifest) return `编号 ${plugin.index} · ${plugin.kind}`;
  const parts = [
    `编号 ${plugin.index}`,
    manifest.kind,
    `v${manifest.version}`,
  ];
  if (manifest.author) parts.push(manifest.author);
  return parts.join(" · ");
}

async function loadPlugins() {
  try {
    await pluginStore.load();
  } catch (e) {
    ElMessage.error(`读取插件列表失败：${String(e)}`);
  }
}

async function refreshPlugins() {
  try {
    const list = await pluginStore.refresh();
    const valid = list.filter((plugin) => plugin.valid).length;
    ElMessage.success(`刷新完成：${valid} 个有效插件`);
  } catch (e) {
    ElMessage.error(`刷新插件失败：${String(e)}`);
  }
}

async function importZip() {
  if (pluginStore.importing) return;
  try {
    const selected = await open({
      multiple: false,
      directory: false,
      title: "选择插件 ZIP 包",
      filters: [{ name: "插件包", extensions: ["zip"] }],
    });
    if (!selected || Array.isArray(selected)) return;
    const info = await pluginStore.importZip(selected);
    ElMessage.success(
      `已导入 ${info.manifest?.name || info.kind}（编号 ${info.index}）`,
    );
  } catch (e) {
    ElMessage.error(`导入插件失败：${String(e)}`);
  }
}

async function backupPlugins() {
  if (pluginStore.backingUp) return;
  try {
    const target = await save({
      title: "备份插件目录",
      defaultPath: "plugins-backup.zip",
      filters: [{ name: "ZIP 压缩包", extensions: ["zip"] }],
    });
    if (!target) return;
    const saved = await pluginStore.backup(target);
    ElMessage.success(`插件已备份到 ${saved}`);
  } catch (e) {
    ElMessage.error(`备份插件失败：${String(e)}`);
  }
}

function toggleNoteUi(plugin: PluginInfo, value: unknown) {
  if (!plugin.valid || !plugin.manifest?.ui) return;
  pluginStore.setNoteUiEnabled(plugin.index, plugin.kind, Boolean(value));
}

async function openPreview(plugin: PluginInfo) {
  const requestId = ++previewRequestId;
  previewPlugin.value = plugin;
  previewVisible.value = true;
  previewTitle.value = pluginTitle(plugin);
  previewUrl.value = "";
  previewError.value = "";
  previewLoading.value = true;
  try {
    const url = await pluginStore.getUiUrl(plugin.kind, plugin.index);
    if (requestId !== previewRequestId) return;
    previewUrl.value = url;
    previewFrameKey.value += 1;
  } catch (e) {
    if (requestId !== previewRequestId) return;
    previewError.value = String(e);
  } finally {
    if (requestId === previewRequestId) previewLoading.value = false;
  }
}

function retryPreview() {
  if (!previewPlugin.value) return;
  void openPreview(previewPlugin.value);
}

function reloadPreview() {
  if (!previewUrl.value || previewLoading.value) return;
  previewFrameKey.value += 1;
}

onMounted(() => {
  pluginStore.syncNoteUiRefs();
  void loadPlugins();
});
</script>

<template>
  <div class="plugins-view">
    <div class="page-header">
      <h1>插件</h1>
      <span class="spacer" />
      <el-button
        :icon="Refresh"
        :loading="pluginStore.refreshing"
        @click="refreshPlugins"
      >
        刷新
      </el-button>
      <el-button
        :icon="Upload"
        :loading="pluginStore.importing"
        @click="importZip"
      >
        导入 ZIP
      </el-button>
      <el-button
        :icon="Download"
        :loading="pluginStore.backingUp"
        @click="backupPlugins"
      >
        备份
      </el-button>
    </div>

    <div class="plugins-body">
      <el-alert
        v-if="hasWebviewWarning"
        type="warning"
        :closable="false"
        show-icon
        title="WebView2 版本过低或不可用"
        :description="`当前版本 ${pluginStore.webview2?.version ?? 'unknown'}，插件 UI 的 iframe 子资源可能无法正常加载。`"
      />

      <el-alert
        v-if="pluginStore.error"
        type="error"
        :closable="false"
        show-icon
        title="插件列表加载失败"
        :description="pluginStore.error"
      />

      <div class="summary-row">
        <span>共 {{ plugins.length }} 个实例，{{ validCount }} 个可用</span>
        <span class="summary-tip">
          开启“侧边栏显示”后，左侧导航“笔记”下方会显示对应插件按钮，点击打开独立 UI
        </span>
      </div>

      <el-skeleton v-if="pluginStore.loading && !plugins.length" :rows="4" animated />

      <div v-else-if="!plugins.length" class="empty-state">
        <el-icon :size="36"><Grid /></el-icon>
        <p>还没有安装插件</p>
        <p class="empty-tip">导入符合契约的 ZIP 包即可开始使用</p>
        <el-button type="primary" :icon="Upload" @click="importZip">
          导入 ZIP
        </el-button>
      </div>

      <div v-else class="plugin-list">
        <section
          v-for="plugin in plugins"
          :key="`${plugin.index}:${plugin.kind}`"
          class="plugin-card"
          :class="{ damaged: !plugin.valid }"
        >
          <div class="card-head">
            <div class="card-title-wrap">
              <div class="card-title-row">
                <h2>{{ pluginTitle(plugin) }}</h2>
                <el-tag v-if="plugin.valid" type="success" size="small">
                  可用
                </el-tag>
                <el-tag v-else type="danger" size="small">损坏</el-tag>
                <el-tag
                  v-if="plugin.manifest?.ui"
                  type="info"
                  size="small"
                  effect="plain"
                >
                  含 UI
                </el-tag>
              </div>
              <div class="card-meta">{{ pluginMeta(plugin) }}</div>
              <p v-if="plugin.manifest?.description" class="card-desc">
                {{ plugin.manifest.description }}
              </p>
            </div>
            <div v-if="plugin.valid && plugin.manifest?.ui" class="card-actions">
              <el-button
                size="small"
                :icon="View"
                @click="openPreview(plugin)"
              >
                打开 UI
              </el-button>
            </div>
          </div>

          <div v-if="!plugin.valid" class="damage-box">
            <el-icon><Warning /></el-icon>
            <span>{{ plugin.error || "插件状态异常" }}</span>
          </div>

          <div
            v-if="plugin.valid && plugin.manifest?.ui"
            class="ui-switch-row"
          >
            <div class="switch-text">
              <div class="switch-label">侧边栏显示</div>
              <div class="switch-desc">
                在左侧导航“笔记”下方显示按钮，点击后打开该插件的独立 UI
              </div>
            </div>
            <el-switch
              :model-value="
                pluginStore.isNoteUiEnabled(plugin.index, plugin.kind)
              "
              @change="toggleNoteUi(plugin, $event)"
            />
          </div>
        </section>
      </div>
    </div>

    <el-dialog
      v-model="previewVisible"
      :title="previewTitle"
      width="82%"
      top="5vh"
      destroy-on-close
      class="plugin-ui-dialog"
    >
      <div class="plugin-ui-body">
        <div v-if="previewLoading" class="plugin-ui-state">
          正在加载插件 UI…
        </div>
        <div v-else-if="previewError" class="plugin-ui-state error">
          <p>{{ previewError }}</p>
          <el-button size="small" @click="retryPreview">重试</el-button>
        </div>
        <iframe
          v-else-if="previewUrl"
          :key="previewFrameKey"
          :src="previewUrl"
          class="plugin-ui-frame"
          sandbox="allow-scripts allow-same-origin allow-forms allow-modals"
          :title="`${previewTitle} UI`"
        />
      </div>
      <template #footer>
        <el-button
          :icon="Refresh"
          :disabled="!previewUrl || previewLoading"
          @click="reloadPreview"
        >
          重新加载
        </el-button>
        <el-button @click="previewVisible = false">关闭</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.plugins-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.plugins-body {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
  width: 100%;
  max-width: 860px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.summary-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  font-size: 12px;
  color: var(--text-muted);
}
.summary-tip {
  color: var(--text-muted);
}
.empty-tip {
  margin-top: -4px;
  font-size: 12px;
}
.plugin-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.plugin-card {
  padding: 16px 18px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  box-shadow: var(--shadow-sm);
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.plugin-card.damaged {
  border-color: var(--danger);
}
.card-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}
.card-title-wrap {
  flex: 1;
  min-width: 0;
}
.card-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.card-title-row h2 {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
  color: var(--text);
}
.card-meta {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-muted);
  word-break: break-all;
}
.card-desc {
  margin: 8px 0 0;
  font-size: 13px;
  color: var(--text-secondary);
  line-height: 1.5;
}
.card-actions {
  flex-shrink: 0;
}
.damage-box {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  color: var(--danger);
  font-size: 13px;
  line-height: 1.5;
  word-break: break-word;
}
.damage-box .el-icon {
  margin-top: 3px;
  flex-shrink: 0;
}
.ui-switch-row {
  display: flex;
  align-items: center;
  gap: 16px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.switch-text {
  flex: 1;
  min-width: 0;
}
.switch-label {
  font-size: 13px;
  color: var(--text);
}
.switch-desc {
  margin-top: 2px;
  font-size: 12px;
  color: var(--text-muted);
}
.plugin-ui-body {
  height: 72vh;
  min-height: 360px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
  background: var(--bg-subtle);
}
.plugin-ui-frame {
  width: 100%;
  height: 100%;
  border: none;
  display: block;
  background: #ffffff;
}
.plugin-ui-state {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 24px;
  color: var(--text-muted);
  text-align: center;
}
.plugin-ui-state.error {
  color: var(--danger);
}
@media (max-width: 899px) {
  .plugins-body {
    padding: 16px;
  }
}
</style>
