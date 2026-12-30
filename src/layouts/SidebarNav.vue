<script setup lang="ts">
import { computed, markRaw } from "vue";
import { useRoute } from "vue-router";
import {
  Collection,
  Cpu,
  Expand,
  Fold,
  Grid,
  PriceTag,
  Reading,
  Search,
  Setting,
} from "@element-plus/icons-vue";
import { usePluginStore } from "@/stores/plugin";
import { useUiStore } from "@/stores/ui";

const ui = useUiStore();
const pluginStore = usePluginStore();
const route = useRoute();

const pluginUiItems = computed(() => pluginStore.noteUiPlugins);

const navItems = [
  { to: "/library", label: "书库", icon: markRaw(Collection) },
  { to: "/tags", label: "标签", icon: markRaw(PriceTag) },
  { to: "/search", label: "搜索", icon: markRaw(Search) },
  { to: "/notes", label: "笔记", icon: markRaw(Reading) },
];

function isActive(to: string) {
  return route.path === to || route.path.startsWith(`${to}/`);
}

function pluginUiTitle(plugin: { kind: string; manifest: { name: string } | null }) {
  return plugin.manifest?.name || plugin.kind;
}
</script>

<template>
  <aside class="sidebar" :class="{ collapsed: ui.sidebarCollapsed }">
    <button
      class="nav-item collapse-btn"
      type="button"
      :title="ui.sidebarCollapsed ? '展开侧栏' : '收起侧栏'"
      @click="ui.toggleSidebar()"
    >
      <el-icon :size="18">
        <Expand v-if="ui.sidebarCollapsed" />
        <Fold v-else />
      </el-icon>
      <span class="label">收起</span>
    </button>

    <div class="brand">
      <el-icon :size="20"><Reading /></el-icon>
      <span class="label brand-name">Amber</span>
    </div>

    <nav class="nav">
      <template v-for="item in navItems" :key="item.to">
        <RouterLink
          :to="item.to"
          class="nav-item"
          :class="{ active: isActive(item.to) }"
          :title="item.label"
        >
          <el-icon :size="18"><component :is="item.icon" /></el-icon>
          <span class="label">{{ item.label }}</span>
        </RouterLink>
        <template v-if="item.to === '/notes'">
          <RouterLink
            v-for="plugin in pluginUiItems"
            :key="`${plugin.index}:${plugin.kind}`"
            :to="{
              name: 'plugin-ui',
              params: { kind: plugin.kind, index: plugin.index },
            }"
            class="nav-item plugin-ui-item"
            :class="{
              active:
                route.name === 'plugin-ui' &&
                route.params.kind === plugin.kind &&
                Number(route.params.index) === plugin.index,
            }"
            :title="`${pluginUiTitle(plugin)} #${plugin.index}`"
          >
            <el-icon :size="18"><Cpu /></el-icon>
            <span class="label">{{ pluginUiTitle(plugin) }}</span>
          </RouterLink>
        </template>
      </template>
    </nav>

    <div class="bottom">
      <RouterLink
        to="/settings"
        class="nav-item"
        :class="{ active: isActive('/settings') }"
        title="设置"
      >
        <el-icon :size="18"><Setting /></el-icon>
        <span class="label">设置</span>
      </RouterLink>
      <RouterLink
        to="/plugins"
        class="nav-item"
        :class="{ active: isActive('/plugins') }"
        title="插件"
      >
        <el-icon :size="18"><Grid /></el-icon>
        <span class="label">插件</span>
      </RouterLink>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  padding: 12px 10px;
  background: var(--bg-subtle);
  border-right: 1px solid var(--border);
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.sidebar.collapsed {
  padding: 12px 8px;
}
.sidebar.collapsed .label {
  display: none;
}
.sidebar.collapsed .brand {
  justify-content: center;
  padding: 0;
}
.sidebar.collapsed .nav-item {
  justify-content: center;
  gap: 0;
  padding: 0;
}
.sidebar.collapsed .nav-item.active::before {
  left: -8px;
}

.collapse-btn {
  flex-shrink: 0;
  margin-bottom: 6px;
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 40px;
  padding: 0 10px;
  margin-bottom: 8px;
  color: var(--primary);
  flex-shrink: 0;
}
.brand-name {
  font-size: 16px;
  font-weight: 700;
  letter-spacing: 0.02em;
  color: var(--text);
}

.nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.plugin-ui-item .label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 38px;
  padding: 0 10px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: 14px;
  text-decoration: none;
  cursor: pointer;
  position: relative;
  white-space: nowrap;
  transition: background-color 0.15s, color 0.15s;
  width: 100%;
}
.nav-item:hover {
  background: var(--bg-hover);
  color: var(--text);
}
.nav-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}
.nav-item.active::before {
  content: "";
  position: absolute;
  left: -10px;
  top: 8px;
  bottom: 8px;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: var(--primary);
}

.bottom {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-top: 8px;
  border-top: 1px solid var(--border);
  flex-shrink: 0;
}

@media (max-width: 1199px) {
  .sidebar,
  .sidebar.collapsed {
    padding: 12px 8px;
  }
  .sidebar .label {
    display: none;
  }
  .sidebar .brand,
  .sidebar.collapsed .brand {
    justify-content: center;
    padding: 0;
  }
  .nav-item,
  .sidebar.collapsed .nav-item {
    justify-content: center;
    gap: 0;
    padding: 0;
  }
  .nav-item.active::before {
    left: -8px;
  }
  .collapse-btn {
    display: none;
  }
}

@media (max-width: 899px) {
  .sidebar,
  .sidebar.collapsed {
    flex-direction: row;
    align-items: center;
    padding: 0 12px;
    border-right: none;
    border-bottom: 1px solid var(--border);
    gap: 4px;
  }
  .brand,
  .sidebar.collapsed .brand {
    justify-content: flex-start;
    margin: 0 8px 0 0;
    height: auto;
  }
  .nav {
    flex-direction: row;
    flex: 1;
    overflow-x: auto;
    overflow-y: hidden;
  }
  .bottom {
    flex-direction: row;
    padding-top: 0;
    border-top: none;
  }
  .nav-item,
  .sidebar.collapsed .nav-item {
    width: auto;
    height: 34px;
    padding: 0 10px;
    gap: 10px;
  }
  .nav-item.active::before {
    display: none;
  }
  .collapse-btn {
    display: none;
  }
}
</style>
