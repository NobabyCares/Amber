<script setup lang="ts">
import { ref } from "vue";

import PluginSettingFrame from "./PluginSettingFrame.vue";

const settingsKind = ref<string | null>(null);
</script>

<template>
  <div>
    <button @click="settingsKind = 'hello_wasm_db'">hello_wasm_db 设置</button>

    <!-- 模态框 -->
    <div v-if="settingsKind" class="modal-overlay">
      <div class="modal-body">
        <PluginSettingFrame :kind="settingsKind" @close="settingsKind = null" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.4);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}
.modal-body {
  width: 720px;
  height: 520px;
}
</style>
