<script setup lang="ts">
import { ref, computed, onMounted, onBeforeUnmount } from "vue";
import { pluginApi } from "@/api";
import type { DbRequest, DbResponse } from "@/types";

interface Props {
  kind: string;
}
const props = defineProps<Props>();
const emit = defineEmits<{ close: [] }>();

type FrameStatus = "checking" | "ready" | "unsupported" | "error";

const status = ref<FrameStatus>("checking");
const errorMsg = ref("");
const iframeRef = ref<HTMLIFrameElement | null>(null);

const isWindows = computed(() => /Windows/i.test(navigator.userAgent));

const iframeSrc = computed(() => {
  const path = `${props.kind}/ui/index.html`;
  return isWindows.value
    ? `http://plugin-ui.localhost/${path}`
    : `plugin-ui://localhost/${path}`;
});

let readyTimer: number | null = null;

onMounted(async () => {
  if (isWindows.value) {
    try {
      // ✅ 走 api
      const ws = await pluginApi.getWebView2Status();
      if (!ws.sufficient) {
        status.value = "unsupported";
        errorMsg.value = `当前 WebView2 版本 ${ws.version} 低于插件 UI 所需的 1.0.2365.46，请更新系统 WebView2 运行时后再试`;
        return;
      }
    } catch (e) {
      status.value = "error";
      errorMsg.value = `环境检查失败：${String(e)}`;
      return;
    }
  }

  status.value = "ready";
  window.addEventListener("message", onMessage);

  // 超时兜底
  readyTimer = window.setTimeout(() => {
    if (status.value === "ready") {
      status.value = "error";
      errorMsg.value = "插件 UI 加载超时（5 秒内未收到 ready 消息）";
    }
  }, 5000);
});

onBeforeUnmount(() => {
  window.removeEventListener("message", onMessage);
  if (readyTimer !== null) {
    clearTimeout(readyTimer);
    readyTimer = null;
  }
});

async function onMessage(ev: MessageEvent) {
  const frame = iframeRef.value;
  if (!frame || ev.source !== frame.contentWindow) return;

  const data = ev.data;
  if (!data || typeof data !== "object") return;

  if (data.type === "ready") {
    if (readyTimer !== null) {
      clearTimeout(readyTimer);
      readyTimer = null;
    }
    console.log(`[plugin-ui:${props.kind}] iframe 已就绪`);
    return;
  }

  if (data.type === "db_query" && typeof data.requestId === "string") {
    await handleDbQuery(data.requestId, data.payload as DbRequest);
    return;
  }
}

async function handleDbQuery(requestId: string, payload: DbRequest) {
  const frame = iframeRef.value;
  if (!frame?.contentWindow) return;

  let resp: DbResponse;
  try {
    // ✅ 走 api
    resp = await pluginApi.pluginDbQuery(props.kind, payload);
  } catch (e) {
    resp = { ok: false, error: String(e) };
  }

  frame.contentWindow.postMessage(
    { type: "db_result", requestId, payload: resp },
    "*",
  );
}

function onIframeLoad() {
  console.log(`[plugin-ui:${props.kind}] iframe load 事件触发`);
}

function onIframeError() {
  status.value = "error";
  errorMsg.value = "iframe 加载失败（可能是协议未注册或文件缺失）";
}
</script>

<template>
  <!-- 模板保持不变，直接粘贴原来的 template 代码即可 -->
  <div class="plugin-settings-frame">
    <div class="header">
      <span class="title">插件设置：{{ kind }}</span>
      <button class="close-btn" @click="emit('close')">关闭</button>
    </div>

    <div v-if="status === 'checking'" class="hint">检查环境…</div>
    <div
      v-else-if="status === 'unsupported' || status === 'error'"
      class="hint err"
    >
      {{ errorMsg }}
    </div>
    <iframe
      v-else
      ref="iframeRef"
      :src="iframeSrc"
      sandbox="allow-scripts"
      class="frame"
      @load="onIframeLoad"
      @error="onIframeError"
    />
  </div>
</template>

<style scoped>
/* 样式保持不变，直接粘贴原来的 style 即可 */
.plugin-settings-frame {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  border: 1px solid #ddd;
  border-radius: 6px;
  overflow: hidden;
  background: #fff;
}
.header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 8px 12px;
  border-bottom: 1px solid #eee;
  background: #fafafa;
}
.title {
  font-size: 14px;
  font-weight: 600;
}
.close-btn {
  padding: 4px 10px;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #fff;
  cursor: pointer;
  font-size: 13px;
}
.close-btn:hover {
  background: #f0f0f0;
}
.hint {
  padding: 24px;
  color: #666;
  font-size: 14px;
  text-align: center;
}
.hint.err {
  color: #c0392b;
}
.frame {
  flex: 1;
  width: 100%;
  border: none;
  background: #fff;
}
</style>
