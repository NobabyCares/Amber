import { describe, expect, it } from "vitest";
import {
  findMarkdownPluginTags,
  findPluginTagsInText,
  formatPluginTagSource,
  normalizePluginKindSpecs,
  parsePluginTagSource,
  type PluginKindSpec,
} from "./tagSyntax";

const specs: PluginKindSpec[] = [
  { kind: "hello_wasm", kindClose: true },
  { kind: "echo_wasm", kindClose: false },
];

describe("tagSyntax", () => {
  it("normalizes specs, deduplicates kinds and skips invalid kinds", () => {
    const normalized = normalizePluginKindSpecs([
      { kind: "short", kindClose: true },
      { kind: "short", kindClose: false },
      { kind: "bad kind", kindClose: true },
      { kind: "longer_kind", kindClose: true },
    ]);
    expect(normalized).toEqual([
      { kind: "longer_kind", kindClose: true },
      { kind: "short", kindClose: true },
    ]);
  });

  it("finds self-closing and paired tags in plain text", () => {
    const text = "前 <hello_wasm/> 中 <echo_wasm>你好</echo_wasm> 后";
    const matches = findPluginTagsInText(text, specs);
    expect(matches).toHaveLength(2);
    expect(matches[0]).toMatchObject({
      kind: "hello_wasm",
      kindClose: true,
      content: "",
      source: "<hello_wasm/>",
    });
    expect(matches[1]).toMatchObject({
      kind: "echo_wasm",
      kindClose: false,
      content: "你好",
      source: "<echo_wasm>你好</echo_wasm>",
    });
    expect(text.slice(matches[0]!.start, matches[0]!.end)).toBe("<hello_wasm/>");
  });

  it("rejects syntax that does not match kind_close", () => {
    const text = "<hello_wasm>内容</hello_wasm> <echo_wasm/>";
    expect(findPluginTagsInText(text, specs)).toEqual([]);
  });

  it("keeps outer paired tag when tags are nested", () => {
    const matches = findPluginTagsInText(
      "<echo_wasm>a <hello_wasm/> b</echo_wasm>",
      specs,
    );
    expect(matches).toHaveLength(1);
    expect(matches[0]).toMatchObject({
      kind: "echo_wasm",
      content: "a <hello_wasm/> b",
    });
  });

  it("supports editing self-closing and paired tag sources", () => {
    const selfClosing = parsePluginTagSource("<hello_wasm/>", specs);
    expect(selfClosing).toMatchObject({
      kind: "hello_wasm",
      kindClose: true,
      content: "",
    });

    const changedKind = parsePluginTagSource(
      "<echo_wasm>新的内容</echo_wasm>",
      specs,
    );
    expect(changedKind).toMatchObject({
      kind: "echo_wasm",
      kindClose: false,
      content: "新的内容",
    });

    // 与 kind_close 不匹配或内容不完整的源码不能提交为节点属性
    expect(parsePluginTagSource("<hello_wasm>内容</hello_wasm>", specs)).toBeNull();
    expect(parsePluginTagSource("<hello_wasm/", specs)).toBeNull();
  });

  it("formats and parses single tag sources", () => {
    expect(
      formatPluginTagSource({ kind: "hello_wasm", kindClose: true, content: "" }),
    ).toBe("<hello_wasm/>");
    expect(
      formatPluginTagSource({
        kind: "echo_wasm",
        kindClose: false,
        content: "abc",
      }),
    ).toBe("<echo_wasm>abc</echo_wasm>");

    expect(parsePluginTagSource("  <hello_wasm/>  ", specs)?.kind).toBe(
      "hello_wasm",
    );
    expect(parsePluginTagSource("<echo_wasm>abc</echo_wasm>", specs)?.content).toBe(
      "abc",
    );
    expect(parsePluginTagSource("前缀 <hello_wasm/>", specs)).toBeNull();
    expect(parsePluginTagSource("<unknown/>", specs)).toBeNull();
  });

  it("ignores fenced code, inline code and indented code blocks", () => {
    const markdown = [
      "正文 <hello_wasm/>",
      "",
      "```md",
      "<hello_wasm/> <echo_wasm>code</echo_wasm>",
      "```",
      "",
      "~~~",
      "<hello_wasm/>",
      "~~~",
      "",
      "行内 `<hello_wasm/>` 与 ``<echo_wasm>x</echo_wasm>`` 之外 <echo_wasm>ok</echo_wasm>",
      "",
      "    <hello_wasm/>",
    ].join("\n");
    const matches = findMarkdownPluginTags(markdown, specs);
    expect(matches.map((match) => match.kind)).toEqual([
      "hello_wasm",
      "echo_wasm",
    ]);
    expect(matches[1]?.content).toBe("ok");
  });

  it("finds paired tags spanning lines outside code blocks", () => {
    const markdown = "<echo_wasm>第一行\n第二行</echo_wasm>";
    const matches = findMarkdownPluginTags(markdown, specs);
    expect(matches).toHaveLength(1);
    expect(matches[0]?.content).toBe("第一行\n第二行");
  });
});
