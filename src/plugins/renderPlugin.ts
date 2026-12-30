import DOMPurify from "dompurify";
import type { DispatchResult } from "@/types";

export const PLUGIN_SHADOW_BASE_CSS = `
:host {
  display: block;
  color: inherit;
  font: inherit;
  line-height: 1.6;
}
.plugin-content {
  min-width: 0;
  overflow-wrap: anywhere;
}
.plugin-content img {
  max-width: 100%;
  height: auto;
}
`;

const PURIFY_OPTIONS = {
  USE_PROFILES: { html: true },
  FORBID_TAGS: [
    "script",
    "style",
    "iframe",
    "object",
    "embed",
    "link",
    "meta",
    "base",
    "form",
  ],
  FORBID_ATTR: ["srcdoc"],
};

/** 插件返回的 HTML 必须先清洗，再写入 Shadow DOM。 */
export function sanitizePluginHtml(html: string): string {
  return String(DOMPurify.sanitize(html ?? "", PURIFY_OPTIONS));
}

/**
 * 将插件结果渲染到独立 Shadow DOM：
 * - CSS 通过 style.textContent 写入（不解析为 HTML）；
 * - HTML 经 DOMPurify 清洗后再写 innerHTML；
 * - 每次渲染都替换整个 shadow 内容，避免残留旧结果。
 */
export function renderPluginResultToShadow(
  host: HTMLElement,
  result: Pick<DispatchResult, "html" | "css">,
): void {
  const shadow = host.shadowRoot ?? host.attachShadow({ mode: "open" });
  const style = document.createElement("style");
  style.textContent = `${PLUGIN_SHADOW_BASE_CSS}\n${result.css ?? ""}`;

  const content = document.createElement("div");
  content.className = "plugin-content";
  content.innerHTML = sanitizePluginHtml(result.html);

  shadow.replaceChildren(style, content);
}

export function clearPluginShadow(host: HTMLElement | null): void {
  host?.shadowRoot?.replaceChildren();
}
