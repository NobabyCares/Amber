// src/plugins/plugin_widget.ts
import { WidgetType } from "@codemirror/view";
import DOMPurify from "dompurify";
import { pluginApi } from "@/api";
import { pluginRegistry } from "@/plugins/plugin_registry";
import { getPluginCss } from "@/plugins/style_cache";

const htmlCache = new Map<string, string>();

export class PluginWidget extends WidgetType {
  constructor(
    readonly kind: string,
    readonly content: string,
    readonly options: { block?: boolean; startPos?: number; endPos?: number } = {},
  ) {
    super();
  }

  eq(other: PluginWidget): boolean {
    return (
      other.kind === this.kind &&
      other.content === this.content &&
      other.options.block === this.options.block
    );
  }

  toDOM(): HTMLElement {
    const host = document.createElement("div");
    host.className = this.options.block ? "cm-plugin-widget cm-plugin-widget-block" : "cm-plugin-widget";
    
    // ★ 外层包裹器，用于绝对定位工具栏
    const wrapper = document.createElement("div");
    wrapper.className = "cm-plugin-wrapper";
    
    // ★ 鼠标移入/移出时，显示/隐藏工具栏
    wrapper.addEventListener("mouseenter", () => toolbar.style.display = "flex");
    wrapper.addEventListener("mouseleave", () => toolbar.style.display = "none");

    // 工具栏
    const toolbar = document.createElement("div");
    toolbar.className = "cm-plugin-toolbar";
    toolbar.style.display = "none"; // 默认隐藏
    toolbar.innerHTML = `
      <span style="color: #396cd8; font-weight: bold; margin-right: 8px;">${this.kind}</span>
      <button class="action-btn copy-btn">📋 复制文字</button>
    `;

    // 渲染区
    const contentDiv = document.createElement("div");
    contentDiv.className = "cm-plugin-content";
    contentDiv.innerHTML = `<span style="color: #888;">加载中...</span>`;

    wrapper.appendChild(toolbar);
    wrapper.appendChild(contentDiv);
    host.appendChild(wrapper);

    if (!pluginRegistry.has(this.kind)) {
      contentDiv.textContent = `[未安装: ${this.kind}]`;
      contentDiv.style.color = "orange";
      return host;
    }

    this.render(contentDiv, toolbar);

    return host;
  }

  private async render(contentDiv: HTMLElement, toolbar: HTMLElement) {
    try {
      const css = await getPluginCss(this.kind);
      const cacheKey = `${this.kind}\u0000${this.content}`;
      let html = htmlCache.get(cacheKey);
      
      if (!html) {
        html = await pluginApi.dispatchDynamicTag({
          kind: this.kind,
          content: this.content,
        });
        htmlCache.set(cacheKey, html);
      }

      const safeHtml = DOMPurify.sanitize(html, {
        ALLOWED_TAGS: ["span", "div", "p", "b", "i", "strong", "em", "br", "button", "a", "code", "pre", "ul", "ol", "li"],
        ALLOWED_ATTR: ["class", "data-action", "href", "title"],
      });

      contentDiv.innerHTML = `<style>${css}</style>${safeHtml}`;

      // ★ 绑定复制事件
      const copyBtn = toolbar.querySelector(".copy-btn") as HTMLButtonElement;
      copyBtn?.addEventListener("click", (e) => {
        e.stopPropagation(); // 阻止冒泡
        const text = contentDiv.textContent || "";
        navigator.clipboard.writeText(text);
        alert("已复制: " + text);
      });

    } catch (e) {
      contentDiv.innerHTML = `<span style="color: red;">[${this.kind} 失败: ${e}]</span>`;
    }
  }

  get isAtomic(): boolean {
    return true;
  }
}
