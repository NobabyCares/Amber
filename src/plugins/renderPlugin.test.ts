// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import {
  clearPluginShadow,
  renderPluginResultToShadow,
  sanitizePluginHtml,
} from "./renderPlugin";

describe("renderPlugin", () => {
  it("sanitizes HTML before writing into Shadow DOM", () => {
    const sanitized = sanitizePluginHtml(
      '<div onclick="alert(1)">安全<script>alert(2)</script><a href="javascript:alert(3)">x</a></div>',
    );
    expect(sanitized).toContain("安全");
    expect(sanitized).not.toContain("<script");
    expect(sanitized).not.toContain("onclick");
    expect(sanitized).not.toContain("javascript:");

    const host = document.createElement("div");
    document.body.appendChild(host);
    renderPluginResultToShadow(host, {
      html: '<p onclick="x()">内容</p><script>window.__x = 1</script>',
      css: ".a { color: red } </style><script>alert(1)</script>",
    });

    const shadow = host.shadowRoot;
    expect(shadow).not.toBeNull();
    expect(shadow!.querySelectorAll("script")).toHaveLength(0);
    const style = shadow!.querySelector("style");
    expect(style?.textContent).toContain(".a { color: red }");
    expect(style?.textContent).toContain("script>alert(1)");
    const content = shadow!.querySelector(".plugin-content");
    expect(content?.textContent).toContain("内容");
    expect(content?.innerHTML).not.toContain("onclick");

    clearPluginShadow(host);
    expect(shadow!.childNodes).toHaveLength(0);
    host.remove();
  });

  it("replaces previous shadow content on re-render", () => {
    const host = document.createElement("div");
    renderPluginResultToShadow(host, { html: "<p>旧</p>", css: "" });
    renderPluginResultToShadow(host, { html: "<p>新</p>", css: ".b{}" });
    expect(host.shadowRoot!.querySelectorAll(".plugin-content")).toHaveLength(
      1,
    );
    expect(host.shadowRoot!.textContent).toContain("新");
    expect(host.shadowRoot!.textContent).not.toContain("旧");
  });
});
