<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import { useRouter } from "vue-router";
import { usePluginStore } from "@/stores/plugin";
import { useUiStore } from "@/stores/ui";
import SidebarNav from "./SidebarNav.vue";

const router = useRouter();
const pluginStore = usePluginStore();
const ui = useUiStore();

function onKeydown(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    router.push("/search");
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  pluginStore.syncNoteUiRefs();
  // 提前加载插件列表，笔记页插件标签与左侧插件 UI 按钮无需等待进入插件页
  pluginStore.load().catch(() => {
    /* 错误已写入 store，插件页会展示 */
  });
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <div class="app-shell" :class="{ 'sidebar-collapsed': ui.sidebarCollapsed }">
    <SidebarNav />
    <main class="app-content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.app-shell {
  display: grid;
  grid-template-columns: var(--sidebar-w) minmax(0, 1fr);
  height: 100%;
  background: var(--bg-app);
  transition: grid-template-columns 0.18s ease;
}
.app-shell.sidebar-collapsed {
  grid-template-columns: 64px minmax(0, 1fr);
}

.app-content {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}

@media (max-width: 1199px) {
  .app-shell,
  .app-shell.sidebar-collapsed {
    grid-template-columns: 56px minmax(0, 1fr);
  }
}

@media (max-width: 899px) {
  .app-shell {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: 48px minmax(0, 1fr);
  }
}
</style>
