<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { NodeViewWrapper, nodeViewProps } from "@tiptap/vue-3";
import { pluginApi } from "@/api";
import { usePluginStore } from "@/stores/plugin";
import {
  pluginDisplayName,
  pluginInstancesForKind,
  pluginKindSpecs,
  resolvePluginIndex,
  validPluginInstancesForKind,
} from "@/plugins/pluginRegistry";
import {
  clearPluginShadow,
  renderPluginResultToShadow,
} from "@/plugins/renderPlugin";
import {
  formatPluginTagSource,
  parsePluginTagSource,
  type PluginKindSpec,
} from "@/plugins/tagSyntax";
import type { DispatchResult, PluginArgs } from "@/types";

type PluginTagViewMode = "split" | "source" | "render";

const VIEW_MODES: Array<{
  value: PluginTagViewMode;
  label: string;
  title: string;
}> = [
  { value: "split", label: "左右", title: "左右分栏" },
  { value: "source", label: "源码", title: "仅源码，不渲染" },
  { value: "render", label: "渲染", title: "仅渲染" },
];

function normalizeViewMode(value: unknown): PluginTagViewMode {
  return value === "source" || value === "render" ? value : "split";
}

const props = defineProps(nodeViewProps);
const pluginStore = usePluginStore();

const shadowHost = ref<HTMLDivElement | null>(null);
const loading = ref(false);
const rendered = ref(false);
const error = ref("");
const sourceEditing = ref(false);

let requestId = 0;
let dispatchTimer: number | null = null;
let mounted = false;
let disposed = false;

const attrsKind = computed(() => String(props.node.attrs.kind ?? ""));
const attrsContent = computed(() => String(props.node.attrs.content ?? ""));
const attrsKindClose = computed(() => props.node.attrs.kindClose !== false);
const attrsIndex = computed<number | null>(() => {
  const raw = props.node.attrs.index;
  return typeof raw === "number" && Number.isInteger(raw) && raw > 0
    ? raw
    : null;
});
const attrsRawSource = computed<string | null>(() => {
  const raw = props.node.attrs.rawSource;
  return typeof raw === "string" ? raw : null;
});
const attrsViewMode = computed<PluginTagViewMode>(() =>
  normalizeViewMode(props.node.attrs.viewMode),
);

const canonicalTagSource = computed(() =>
  formatPluginTagSource({
    kind: attrsKind.value,
    kindClose: attrsKindClose.value,
    content: attrsContent.value,
  }),
);

/** 已提交到节点的源码；未识别标签保留 rawSource 原文。 */
const committedSource = computed(() =>
  attrsRawSource.value !== null
    ? attrsRawSource.value
    : canonicalTagSource.value,
);

const sourceDraft = ref(committedSource.value);

const parseSpecs = computed<PluginKindSpec[]>(() => {
  const specs = pluginKindSpecs(pluginStore.plugins);
  if (
    !pluginStore.loaded &&
    attrsRawSource.value === null &&
    attrsKind.value &&
    !specs.some((spec) => spec.kind === attrsKind.value)
  ) {
    // 插件列表尚未返回时避免已有标签闪现成原文，加载完成后再按真实范围判定
    specs.push({
      kind: attrsKind.value,
      kindClose: attrsKindClose.value,
    });
  }
  return specs;
});

const activeMatch = computed(() => {
  if (attrsRawSource.value !== null) return null;
  return parsePluginTagSource(canonicalTagSource.value, parseSpecs.value);
});

const targetKind = computed(() => activeMatch.value?.kind ?? "");
const explicitIndex = computed<number | null>(() =>
  activeMatch.value ? attrsIndex.value : null,
);

const allInstances = computed(() =>
  targetKind.value
    ? pluginInstancesForKind(pluginStore.plugins, targetKind.value)
    : [],
);
const validInstances = computed(() =>
  targetKind.value
    ? validPluginInstancesForKind(pluginStore.plugins, targetKind.value)
    : [],
);
const effectiveIndex = computed(() =>
  targetKind.value
    ? resolvePluginIndex(
        pluginStore.plugins,
        targetKind.value,
        explicitIndex.value,
      )
    : null,
);
const selectedInstance = computed(
  () =>
    validInstances.value.find(
      (plugin) => plugin.index === effectiveIndex.value,
    ) ?? null,
);
const displayTitle = computed(
  () =>
    selectedInstance.value?.manifest?.name ||
    activeMatch.value?.kind ||
    "原始文本",
);

const pluginSignature = computed(() =>
  pluginStore.plugins
    .map(
      (plugin) =>
        `${plugin.index}:${plugin.kind}:${plugin.valid ? "1" : "0"}:${
          plugin.manifest?.kind_close ? "1" : "0"
        }`,
    )
    .join("|"),
);

const kindMissing = computed(
  () =>
    !!activeMatch.value &&
    pluginStore.loaded &&
    allInstances.value.length === 0,
);
const kindDamaged = computed(
  () =>
    !!activeMatch.value &&
    pluginStore.loaded &&
    allInstances.value.length > 0 &&
    validInstances.value.length === 0,
);
const pluginError = computed(() => {
  if (kindMissing.value) return `未找到插件：${targetKind.value}`;
  if (kindDamaged.value) {
    const detail = allInstances.value
      .map((plugin) => plugin.error)
      .filter(Boolean)
      .join("；");
    return `插件 ${targetKind.value} 不可用${detail ? `：${detail}` : ""}`;
  }
  return "";
});
const renderError = computed(() => pluginError.value || error.value);
const canRetry = computed(
  () => !!activeMatch.value && !pluginError.value && !!error.value,
);

function clearDispatchTimer() {
  if (dispatchTimer !== null) {
    window.clearTimeout(dispatchTimer);
    dispatchTimer = null;
  }
}

/** 使正在进行的渲染请求失效，避免旧结果覆盖新状态。 */
function invalidateRender() {
  clearDispatchTimer();
  requestId += 1;
  loading.value = false;
}

function commitDraftSource() {
  const draft = sourceDraft.value;
  const match = parsePluginTagSource(draft, parseSpecs.value);
  if (match) {
    const attrs: Record<string, unknown> = {};
    if (match.kind !== attrsKind.value) {
      attrs.kind = match.kind;
      attrs.index = null;
    }
    if (match.content !== attrsContent.value) attrs.content = match.content;
    if (match.kindClose !== attrsKindClose.value) {
      attrs.kindClose = match.kindClose;
    }
    if (attrsRawSource.value !== null) attrs.rawSource = null;
    if (Object.keys(attrs).length) props.updateAttributes(attrs);
    sourceDraft.value = formatPluginTagSource({
      kind: match.kind,
      kindClose: match.kindClose,
      content: match.content,
    });
    return;
  }

  // 未落在已安装插件的 WASM 标签范围内：保留原文，不删除也不报错
  if (attrsRawSource.value !== draft) {
    props.updateAttributes({ rawSource: draft });
  }
}

function onSourceFocus() {
  sourceEditing.value = true;
  invalidateRender();
  rendered.value = false;
  error.value = "";
  clearPluginShadow(shadowHost.value);
}

function onSourceInput() {
  // 编辑期间只更新本地草稿，不提交节点属性、不调用 WASM
}

function onSourceBlur() {
  if (!sourceEditing.value) return;
  commitDraftSource();
  sourceEditing.value = false;
  void nextTick(() => refreshRender(0));
}

watch(committedSource, (next) => {
  if (sourceEditing.value) return;
  if (next !== sourceDraft.value) sourceDraft.value = next;
});

function setViewMode(mode: PluginTagViewMode) {
  if (mode === attrsViewMode.value) return;
  if (sourceEditing.value) {
    commitDraftSource();
    sourceEditing.value = false;
  }
  props.updateAttributes({ viewMode: mode });
}

function onSelectInstance(event: Event) {
  if (sourceEditing.value) {
    commitDraftSource();
    sourceEditing.value = false;
  }
  if (!activeMatch.value) return;
  const value = Number((event.target as HTMLSelectElement).value);
  if (!Number.isInteger(value) || value <= 0) return;
  props.updateAttributes({ index: value });
}

function scheduleDispatch(delay = 280) {
  if (!mounted || disposed) return;
  clearDispatchTimer();
  dispatchTimer = window.setTimeout(() => {
    dispatchTimer = null;
    void runDispatch();
  }, delay);
}

async function runDispatch() {
  if (disposed || sourceEditing.value || attrsViewMode.value === "source") {
    return;
  }
  const match = activeMatch.value;
  if (!match) {
    invalidateRender();
    rendered.value = false;
    error.value = "";
    clearPluginShadow(shadowHost.value);
    return;
  }
  if (pluginError.value) {
    invalidateRender();
    rendered.value = false;
    error.value = "";
    clearPluginShadow(shadowHost.value);
    return;
  }

  const currentRequest = ++requestId;
  error.value = "";
  loading.value = true;
  const args: PluginArgs = {
    kind: match.kind,
    content: match.kindClose ? "" : match.content,
  };
  if (effectiveIndex.value !== null) args.index = effectiveIndex.value;

  try {
    const result: DispatchResult = await pluginApi.dispatchDynamicTag(args);
    if (disposed || currentRequest !== requestId) return;
    if (shadowHost.value) {
      renderPluginResultToShadow(shadowHost.value, result);
    }
    rendered.value = true;
  } catch (e) {
    if (disposed || currentRequest !== requestId) return;
    error.value = String(e);
    rendered.value = false;
    clearPluginShadow(shadowHost.value);
  } finally {
    if (currentRequest === requestId) loading.value = false;
  }
}

/**
 * 统一重算渲染状态：源码编辑中或仅源码模式不渲染；
 * 未识别为插件标签时展示原文；识别成功时再延迟调用 WASM。
 */
function refreshRender(delay = 120) {
  if (!mounted || disposed) return;
  clearDispatchTimer();
  requestId += 1;
  loading.value = false;

  if (sourceEditing.value || attrsViewMode.value === "source") {
    return;
  }
  if (!activeMatch.value || pluginError.value) {
    rendered.value = false;
    error.value = "";
    clearPluginShadow(shadowHost.value);
    return;
  }
  error.value = "";
  scheduleDispatch(delay);
}

function retryRender() {
  if (!activeMatch.value || sourceEditing.value) return;
  refreshRender(0);
}

watch(
  [
    () => attrsViewMode.value,
    activeMatch,
    effectiveIndex,
    () => pluginStore.loaded,
    pluginSignature,
    () => pluginStore.plugins,
  ],
  () => refreshRender(),
);

onMounted(() => {
  mounted = true;
  refreshRender(0);
});

onBeforeUnmount(() => {
  mounted = false;
  disposed = true;
  requestId += 1;
  clearDispatchTimer();
  clearPluginShadow(shadowHost.value);
});

const pluginTitle = pluginDisplayName;
</script>

<template>
  <NodeViewWrapper
    as="div"
    class="plugin-tag-node"
    :class="{ selected: props.selected, failed: !!renderError }"
    contenteditable="false"
    data-plugin-tag-node=""
  >
    <div class="plugin-tag-options" @mousedown.stop>
      <span class="plugin-tag-title" :title="committedSource">
        {{ displayTitle }}
      </span>
      <span v-if="activeMatch" class="plugin-tag-kind">
        {{ targetKind }}
      </span>

      <select
        v-if="activeMatch && validInstances.length > 1"
        class="plugin-tag-instance-select"
        :value="effectiveIndex ?? ''"
        aria-label="选择插件实例"
        @change="onSelectInstance"
      >
        <option
          v-for="plugin in validInstances"
          :key="`${plugin.index}:${plugin.kind}`"
          :value="plugin.index"
        >
          {{ pluginTitle(plugin) }} #{{ plugin.index }}
        </option>
      </select>
      <span
        v-else-if="activeMatch && effectiveIndex !== null"
        class="plugin-tag-instance"
      >
        #{{ effectiveIndex }}
      </span>

      <span class="plugin-tag-spacer" />
      <div class="plugin-tag-modes" role="group" aria-label="显示模式">
        <button
          v-for="mode in VIEW_MODES"
          :key="mode.value"
          type="button"
          class="plugin-tag-mode-btn"
          :class="{ active: attrsViewMode === mode.value }"
          :title="mode.title"
          @click="setViewMode(mode.value)"
        >
          {{ mode.label }}
        </button>
      </div>
      <button
        type="button"
        class="plugin-tag-btn"
        :disabled="loading || sourceEditing || !activeMatch"
        @click="retryRender"
      >
        重新渲染
      </button>
      <button
        type="button"
        class="plugin-tag-btn danger"
        @click="props.deleteNode()"
      >
        删除
      </button>
    </div>

    <div class="plugin-tag-body" :class="`mode-${attrsViewMode}`">
      <section v-show="attrsViewMode !== 'render'" class="plugin-tag-pane source-pane">
        <header class="plugin-tag-pane-head">
          <span>源码</span>
          <span class="plugin-tag-pane-hint">
            {{ sourceEditing ? "编辑中，移出输入框后渲染" : "修改后移出输入框渲染" }}
          </span>
        </header>
        <textarea
          v-model="sourceDraft"
          class="plugin-tag-source-input"
          spellcheck="false"
          aria-label="插件标签源码"
          placeholder="例如：&lt;hello_wasm/&gt;"
          @input="onSourceInput"
          @focus="onSourceFocus"
          @blur="onSourceBlur"
          @mousedown.stop
          @click.stop
          @keydown.stop
        ></textarea>
      </section>

      <section v-show="attrsViewMode !== 'source'" class="plugin-tag-pane render-pane">
        <header class="plugin-tag-pane-head">
          <span>渲染</span>
          <span v-if="sourceEditing" class="plugin-tag-rendering">编辑中…</span>
          <span v-else-if="loading" class="plugin-tag-rendering">渲染中…</span>
        </header>
        <div v-if="sourceEditing" class="plugin-tag-editing-hint">
          正在编辑源码，移出输入框后渲染
        </div>
        <pre v-else-if="!activeMatch" class="plugin-tag-raw">{{ committedSource }}</pre>
        <div v-else-if="pluginError" class="plugin-tag-error" role="alert">
          <div class="plugin-tag-error-text">{{ pluginError }}</div>
        </div>
        <div v-else-if="error" class="plugin-tag-error" role="alert">
          <div class="plugin-tag-error-text">{{ error }}</div>
          <button
            v-if="canRetry"
            type="button"
            class="plugin-tag-btn"
            @click="retryRender"
          >
            重试
          </button>
        </div>
        <div
          v-show="!sourceEditing && !!activeMatch && !renderError"
          ref="shadowHost"
          class="plugin-tag-shadow-host"
        ></div>
      </section>
    </div>
  </NodeViewWrapper>
</template>

<style scoped>
.plugin-tag-node {
  margin: 14px 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
  user-select: none;
  transition: border-color 0.15s, box-shadow 0.15s;
}
.plugin-tag-node.selected {
  border-color: var(--primary);
  box-shadow: 0 0 0 2px var(--primary-soft);
}
.plugin-tag-node.failed {
  border-color: var(--danger);
}
.plugin-tag-options {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--bg-subtle);
  font-family: var(--font-ui);
  font-size: 12px;
  color: var(--text-secondary);
}
.plugin-tag-title {
  font-weight: 600;
  color: var(--text);
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.plugin-tag-kind {
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--tag-bg);
  color: var(--tag-text);
  font-family: var(--font-mono);
  font-size: 11px;
}
.plugin-tag-instance {
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 11px;
}
.plugin-tag-instance-select {
  height: 24px;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--bg-surface);
  color: var(--text);
  font-size: 12px;
  outline: none;
}
.plugin-tag-instance-select:focus {
  border-color: var(--primary);
}
.plugin-tag-spacer {
  flex: 1;
}
.plugin-tag-modes {
  display: inline-flex;
  height: 24px;
  border: 1px solid var(--border);
  border-radius: 4px;
  overflow: hidden;
  background: var(--bg-surface);
}
.plugin-tag-mode-btn {
  height: 100%;
  padding: 0 8px;
  border: none;
  border-right: 1px solid var(--border);
  background: transparent;
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
}
.plugin-tag-mode-btn:last-child {
  border-right: none;
}
.plugin-tag-mode-btn:hover {
  background: var(--bg-hover);
  color: var(--text);
}
.plugin-tag-mode-btn.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}
.plugin-tag-btn {
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
}
.plugin-tag-btn:hover:not(:disabled) {
  border-color: var(--primary);
  color: var(--primary);
  background: var(--primary-soft);
}
.plugin-tag-btn:disabled {
  opacity: 0.55;
  cursor: default;
}
.plugin-tag-btn.danger:hover {
  border-color: var(--danger);
  color: var(--danger);
  background: transparent;
}
.plugin-tag-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  align-items: stretch;
  min-height: 180px;
  background: var(--bg-surface);
}
.plugin-tag-body.mode-source,
.plugin-tag-body.mode-render {
  grid-template-columns: minmax(0, 1fr);
}
.plugin-tag-pane {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}
.source-pane {
  border-right: 1px solid var(--border);
  background: var(--bg-subtle);
}
.plugin-tag-body.mode-source .source-pane,
.plugin-tag-body.mode-render .source-pane {
  border-right: none;
}
.render-pane {
  background: var(--bg-surface);
}
.plugin-tag-pane-head {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  padding: 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-family: var(--font-ui);
  font-size: 11px;
  font-weight: 600;
  flex-shrink: 0;
}
.plugin-tag-pane-hint {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
  font-weight: 400;
}
.plugin-tag-rendering {
  color: var(--text-muted);
  font-weight: 400;
}
.plugin-tag-source-input {
  flex: 1;
  width: 100%;
  min-height: 150px;
  padding: 12px;
  border: none;
  outline: none;
  resize: vertical;
  background: transparent;
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
  user-select: text;
}
.plugin-tag-source-input:focus {
  box-shadow: inset 3px 0 0 var(--primary);
}
.plugin-tag-editing-hint {
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 1;
  min-height: 150px;
  padding: 14px;
  color: var(--text-muted);
  font-family: var(--font-ui);
  font-size: 12px;
  text-align: center;
}
.plugin-tag-raw {
  flex: 1;
  min-height: 150px;
  margin: 0;
  padding: 14px 16px;
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
  user-select: text;
}
.plugin-tag-shadow-host {
  flex: 1;
  padding: 14px 16px;
  min-height: 150px;
  user-select: text;
  overflow-wrap: anywhere;
}
.plugin-tag-error {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px 14px;
  color: var(--danger);
  font-family: var(--font-ui);
  font-size: 13px;
  line-height: 1.5;
  user-select: text;
}
.plugin-tag-error-text {
  flex: 1;
  min-width: 0;
  word-break: break-word;
}
</style>
