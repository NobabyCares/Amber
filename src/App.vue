<script setup lang="ts">
import { ref, computed } from "vue";
import { route_view } from "./config/route";

// 当前选中的视图 key
const current = ref<string>(route_view[0]?.key ?? "");

// 根据 key 找到对应组件
const currentComponent = computed(
  () => route_view.find((v) => v.key === current.value)?.component,
);

// 切换视图
function go(key: string) {
  current.value = key;
}
</script>

<template>
  <div style="font-family: sans-serif">
    <!-- 导航按钮区 -->
    <nav
      style="
        display: flex;
        gap: 8px;
        padding: 12px;
        border-bottom: 1px solid #ccc;
      "
    >
      <button
        v-for="v in route_view"
        :key="v.key"
        @click="go(v.key)"
        :style="{
          fontWeight: v.key === current ? 'bold' : 'normal',
          cursor: 'pointer',
        }"
      >
        {{ v.label }}
      </button>
    </nav>

    <!-- 动态渲染当前视图 -->
    <component :is="currentComponent" />
  </div>
</template>
