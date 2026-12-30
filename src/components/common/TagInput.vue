<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ElMessage } from "element-plus";
import { Close, Plus } from "@element-plus/icons-vue";
import { useTagStore } from "@/stores/tag";
import type { Tag } from "@/types";

const props = defineProps<{ identityId: number }>();

const tagStore = useTagStore();
const input = ref("");
const focused = ref(false);
const busy = ref(false);
const inputEl = ref<HTMLInputElement | null>(null);
let searchTimer: number | null = null;

const assigned = computed<Tag[]>(
  () => tagStore.byIdentity[props.identityId] ?? [],
);
const suggestions = computed(() =>
  tagStore.candidates
    .filter((t) => !assigned.value.some((a) => a.id === t.id))
    .slice(0, 10),
);

async function load() {
  try {
    await tagStore.ensureIdentityTags(props.identityId, true);
  } catch (e) {
    ElMessage.error(String(e));
  }
}

onMounted(load);
watch(
  () => props.identityId,
  () => {
    input.value = "";
    focused.value = false;
    void load();
  },
);
onBeforeUnmount(() => {
  if (searchTimer) window.clearTimeout(searchTimer);
});

function onFocus() {
  focused.value = true;
  void refreshCandidates();
}

function onInput() {
  focused.value = true;
  if (searchTimer) window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => void refreshCandidates(), 200);
}

async function refreshCandidates() {
  try {
    await tagStore.searchCandidates(input.value);
  } catch {
    /* 候选加载失败不打断输入 */
  }
}

async function submit(raw: string) {
  const name = raw.trim();
  if (!name || busy.value) return;
  busy.value = true;
  try {
    await tagStore.createAndAddTag(props.identityId, name);
    input.value = "";
    focused.value = false;
    void refreshCandidates();
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    busy.value = false;
  }
}

async function pick(tag: Tag) {
  if (busy.value) return;
  busy.value = true;
  try {
    await tagStore.addTag(props.identityId, tag);
    input.value = "";
    focused.value = false;
  } catch (e) {
    ElMessage.error(String(e));
  } finally {
    busy.value = false;
  }
}

async function remove(tag: Tag) {
  try {
    await tagStore.removeTag(props.identityId, tag.id);
  } catch (e) {
    ElMessage.error(String(e));
  }
}

function onBlur() {
  window.setTimeout(() => {
    focused.value = false;
  }, 150);
}
</script>

<template>
  <div class="tag-input">
    <div class="chips">
      <span v-for="tag in assigned" :key="tag.id" class="chip">
        {{ tag.name }}
        <button
          type="button"
          class="chip-remove"
          :aria-label="`移除标签 ${tag.name}`"
          @click="remove(tag)"
        >
          <el-icon :size="12"><Close /></el-icon>
        </button>
      </span>
      <div class="input-wrap">
        <el-icon class="plus"><Plus /></el-icon>
        <input
          ref="inputEl"
          v-model="input"
          class="tag-field"
          placeholder="添加标签，回车确认"
          :disabled="busy"
          @focus="onFocus"
          @blur="onBlur"
          @input="onInput"
          @keydown.enter.prevent="submit(input)"
          @keydown.esc="focused = false"
        />
      </div>
    </div>

    <ul v-if="focused && suggestions.length" class="suggestions">
      <li v-for="tag in suggestions" :key="tag.id">
        <button type="button" @mousedown.prevent="pick(tag)">
          {{ tag.name }}
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.tag-input {
  position: relative;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 6px 8px;
  min-height: 38px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
  transition: border-color 0.15s;
}
.chips:focus-within {
  border-color: var(--primary);
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 6px 2px 10px;
  border-radius: var(--radius-pill);
  background: var(--tag-bg);
  color: var(--tag-text);
  font-size: 12px;
  line-height: 20px;
}
.chip-remove {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: inherit;
  cursor: pointer;
  opacity: 0.7;
}
.chip-remove:hover {
  opacity: 1;
  background: rgba(0, 0, 0, 0.08);
}
.input-wrap {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: 1;
  min-width: 120px;
  color: var(--text-muted);
}
.tag-field {
  flex: 1;
  min-width: 0;
  height: 24px;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 13px;
}
.tag-field::placeholder {
  color: var(--text-muted);
}
.suggestions {
  position: absolute;
  left: 0;
  right: 0;
  top: calc(100% + 4px);
  z-index: 20;
  margin: 0;
  padding: 4px;
  list-style: none;
  max-height: 220px;
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
  box-shadow: var(--shadow-lg);
}
.suggestions button {
  width: 100%;
  text-align: left;
  padding: 6px 10px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--text);
  font-size: 13px;
  cursor: pointer;
}
.suggestions button:hover {
  background: var(--bg-hover);
}
</style>
