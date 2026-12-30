import { describe, expect, it } from "vitest";
import type { JSONContent } from "@tiptap/core";
import { markdownToTiptapJson, tiptapJsonToMarkdown } from "./converter";
import type { PluginKindSpec } from "@/plugins/tagSyntax";

const pluginSpecs: PluginKindSpec[] = [
  { kind: "hello_wasm", kindClose: true },
  { kind: "echo_wasm", kindClose: false },
];

function findAll(
  node: JSONContent,
  type: string,
  result: JSONContent[] = [],
): JSONContent[] {
  if (node.type === type) result.push(node);
  for (const child of node.content ?? []) findAll(child, type, result);
  return result;
}

function findMarkedTexts(
  node: JSONContent,
  markType: string,
  result: string[] = [],
): string[] {
  if (
    node.type === "text" &&
    node.marks?.some((mark) => mark.type === markType)
  ) {
    result.push(node.text ?? "");
  }
  for (const child of node.content ?? []) {
    findMarkedTexts(child, markType, result);
  }
  return result;
}

describe("markdown converter", () => {
  it("parses common Markdown and GFM nodes", () => {
    const markdown = [
      "# 标题",
      "",
      "**粗体** *斜体* ~~删除~~ `code` [链接](https://example.com)",
      "",
      "- 列表项",
      "",
      "- [ ] 待办",
      "- [x] 完成",
      "",
      "> 引用",
      "",
      "```rust",
      "fn main() {}",
      "```",
      "",
      "| A | B |",
      "| - | - |",
      "| 1 | 2 |",
      "",
      "![图片](https://example.com/a.png)",
      "",
      "---",
    ].join("\n");

    const doc = markdownToTiptapJson(markdown);
    expect(doc.type).toBe("doc");
    expect(findAll(doc, "heading")[0]?.attrs?.level).toBe(1);
    expect(findMarkedTexts(doc, "bold")).toEqual(["粗体"]);
    expect(findMarkedTexts(doc, "italic")).toEqual(["斜体"]);
    expect(findMarkedTexts(doc, "strike")).toEqual(["删除"]);
    expect(findMarkedTexts(doc, "code")).toEqual(["code"]);
    expect(findMarkedTexts(doc, "link")).toEqual(["链接"]);
    expect(findAll(doc, "bulletList")).toHaveLength(1);
    expect(findAll(doc, "taskList")).toHaveLength(1);
    expect(findAll(doc, "blockquote")).toHaveLength(1);
    expect(findAll(doc, "codeBlock")[0]?.content?.[0]?.text).toContain(
      "fn main()",
    );
    expect(findAll(doc, "table")).toHaveLength(1);
    expect(findAll(doc, "image")[0]?.attrs?.src).toBe(
      "https://example.com/a.png",
    );
    expect(findAll(doc, "horizontalRule")).toHaveLength(1);
  });

  it("converts plugin tags into block pluginTag nodes", () => {
    const doc = markdownToTiptapJson(
      "前文 <hello_wasm/> 后文\n\n<echo_wasm>你好</echo_wasm>",
      { pluginSpecs },
    );
    const tags = findAll(doc, "pluginTag");
    expect(tags).toHaveLength(2);
    expect(tags[0]).toMatchObject({
      type: "pluginTag",
      attrs: {
        kind: "hello_wasm",
        content: "",
        kindClose: true,
        index: null,
      },
    });
    expect(tags[1]).toMatchObject({
      type: "pluginTag",
      attrs: {
        kind: "echo_wasm",
        content: "你好",
        kindClose: false,
        index: null,
      },
    });
    const paragraphs = findAll(doc, "paragraph");
    expect(paragraphs.map((p) => p.content?.[0]?.text).filter(Boolean)).toEqual([
      "前文",
      "后文",
    ]);
  });

  it("keeps tags in code blocks and inline code as text", () => {
    const markdown = [
      "`<hello_wasm/>`",
      "",
      "```md",
      "<hello_wasm/>",
      "<echo_wasm>xxx</echo_wasm>",
      "```",
    ].join("\n");
    const doc = markdownToTiptapJson(markdown, { pluginSpecs });
    expect(findAll(doc, "pluginTag")).toHaveLength(0);
    expect(findAll(doc, "codeBlock")[0]?.content?.[0]?.text).toContain(
      "<echo_wasm>xxx</echo_wasm>",
    );
  });

  it("does not convert unknown tags or mismatched syntax", () => {
    const doc = markdownToTiptapJson(
      "<unknown/> <hello_wasm>xxx</hello_wasm> <echo_wasm/>",
      { pluginSpecs },
    );
    expect(findAll(doc, "pluginTag")).toHaveLength(0);
    expect(JSON.stringify(doc)).toContain("<unknown/>");
  });

  it("serializes Tiptap JSON back to Markdown with plugin tags", () => {
    const doc: JSONContent = {
      type: "doc",
      content: [
        {
          type: "heading",
          attrs: { level: 2 },
          content: [{ type: "text", text: "标题" }],
        },
        {
          type: "paragraph",
          content: [{ type: "text", text: "正文" }],
        },
        {
          type: "pluginTag",
          attrs: {
            kind: "hello_wasm",
            content: "",
            kindClose: true,
            index: 2,
          },
        },
        {
          type: "pluginTag",
          attrs: {
            kind: "echo_wasm",
            content: "abc",
            kindClose: false,
            index: null,
          },
        },
      ],
    };
    const markdown = tiptapJsonToMarkdown(doc);
    expect(markdown).toContain("## 标题");
    expect(markdown).toContain("<hello_wasm/>");
    expect(markdown).toContain("<echo_wasm>abc</echo_wasm>");
    expect(markdown).not.toContain("index");

    const reparsed = markdownToTiptapJson(markdown, { pluginSpecs });
    const tags = findAll(reparsed, "pluginTag");
    expect(tags.map((tag) => tag.attrs?.kind)).toEqual([
      "hello_wasm",
      "echo_wasm",
    ]);
    expect(tags[0]?.attrs?.index).toBeNull();
  });

  it("round-trips GFM tables, task lists and images", () => {
    const markdown = [
      "## 标题",
      "",
      "- [x] 完成",
      "- [ ] 待办",
      "",
      "| A | B |",
      "| - | - |",
      "| 1 | 2 |",
      "",
      "![图](img.png)",
    ].join("\n");
    const output = tiptapJsonToMarkdown(markdownToTiptapJson(markdown));
    expect(output).toContain("## 标题");
    expect(output).toContain("- [x] 完成");
    expect(output).toContain("- [ ] 待办");
    expect(output).toContain("| A");
    expect(output).toContain("![图](img.png)");
  });

  it("round-trips legacy plain text Markdown and normalizes CRLF", () => {
    const doc = markdownToTiptapJson("# 舊內容\r\n\r\n段落", { pluginSpecs });
    expect(doc.content?.[0]?.type).toBe("heading");
    expect(doc.content?.[1]?.type).toBe("paragraph");
    expect(markdownToTiptapJson("")).toEqual({
      type: "doc",
      content: [{ type: "paragraph" }],
    });
  });

  it("parses legacy HTML content into Tiptap JSON", () => {
    const doc = markdownToTiptapJson("<p>旧 HTML 内容</p>", { pluginSpecs });
    expect(findAll(doc, "paragraph")[0]?.content?.[0]?.text).toContain(
      "旧 HTML 内容",
    );
  });
});
