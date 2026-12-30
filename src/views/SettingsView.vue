<script setup lang="ts">
import { computed, ref } from "vue";
import { ElMessage } from "element-plus";
import { FolderOpened } from "@element-plus/icons-vue";
import { open } from "@tauri-apps/plugin-dialog";
import { useUiStore } from "@/stores/ui";
import type { ThemeMode } from "@/stores/ui";

const ui = useUiStore();
const settingRoot = ref(false);

const theme = computed<ThemeMode>({
  get: () => ui.theme,
  set: (v) => ui.setTheme(v),
});

const fontSize = computed<number>({
  get: () => ui.fontSize,
  set: (v) => ui.setFontSize(v),
});

const serif = computed<boolean>({
  get: () => ui.serif,
  set: (v) => ui.setSerif(v),
});

async function pickNoteRoot() {
  if (settingRoot.value) return;
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择笔记根目录",
    });
    if (!selected || Array.isArray(selected)) return;
    settingRoot.value = true;
    await ui.setNoteRoot(selected);
    ElMessage.success("笔记根目录已更新");
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    settingRoot.value = false;
  }
}
</script>

<template>
  <div class="settings-view">
    <div class="page-header">
      <h1>设置</h1>
    </div>
    <div class="settings-body">
      <section class="card">
        <h2>存储</h2>
        <div class="row">
          <div class="row-text">
            <div class="row-label">笔记根目录</div>
            <div class="row-desc">笔记正文文件保存的位置，重启后自动恢复</div>
          </div>
          <el-button :icon="FolderOpened" :loading="settingRoot" @click="pickNoteRoot">
            选择目录
          </el-button>
        </div>
        <div class="path-box" :class="{ empty: !ui.noteRoot }">
          {{ ui.noteRoot || "尚未设置（请先选择一个目录再打开笔记）" }}
        </div>
      </section>

      <section class="card">
        <h2>外观</h2>
        <div class="row">
          <div class="row-text">
            <div class="row-label">主题</div>
            <div class="row-desc">浅色、深色或跟随系统</div>
          </div>
          <el-select v-model="theme" class="control">
            <el-option label="跟随系统" value="system" />
            <el-option label="浅色" value="light" />
            <el-option label="深色" value="dark" />
          </el-select>
        </div>
        <div class="row">
          <div class="row-text">
            <div class="row-label">正文字体</div>
            <div class="row-desc">笔记编辑区的阅读字体</div>
          </div>
          <el-switch
            v-model="serif"
            active-text="衬线"
            inactive-text="无衬线"
          />
        </div>
        <div class="row">
          <div class="row-text">
            <div class="row-label">阅读字号</div>
            <div class="row-desc">14 – 20 px</div>
          </div>
          <div class="size-control">
            <el-slider
              v-model="fontSize"
              :min="14"
              :max="20"
              :step="1"
              :show-tooltip="false"
            />
            <span class="size-value">{{ fontSize }}px</span>
          </div>
        </div>
      </section>

      <section class="card">
        <h2>关于</h2>
        <div class="row">
          <div class="row-text">
            <div class="row-label">Amber 阅读</div>
            <div class="row-desc">版本 0.1.0 · Tauri 2</div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.settings-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.settings-body {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
  width: 100%;
  max-width: 720px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.card {
  padding: 18px 20px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  box-shadow: var(--shadow-sm);
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.card h2 {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  color: var(--text-secondary);
}
.row {
  display: flex;
  align-items: center;
  gap: 16px;
}
.row-text {
  flex: 1;
  min-width: 0;
}
.row-label {
  font-size: 14px;
  color: var(--text);
}
.row-desc {
  font-size: 12px;
  color: var(--text-muted);
  margin-top: 2px;
}
.control {
  width: 140px;
  flex-shrink: 0;
}
.size-control {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 220px;
  flex-shrink: 0;
}
.size-control .el-slider {
  flex: 1;
}
.size-value {
  width: 44px;
  text-align: right;
  font-size: 13px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}
.path-box {
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  font-size: 13px;
  color: var(--text-secondary);
  word-break: break-all;
}
.path-box.empty {
  color: var(--text-muted);
}
</style>
