// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import { Editor } from "@tiptap/core";
import { createNoteExtensions } from "@/markdown/extensions";
import type { PluginKindSpec } from "@/plugins/tagSyntax";

const specs: PluginKindSpec[] = [
  { kind: "hello_wasm", kindClose: true },
  { kind: "echo_wasm", kindClose: false },
];

function findNodes(editor: Editor, type: string) {
  const result: Array<{ type: string; attrs: Record<string, unknown> }> = [];
  editor.state.doc.descendants((node) => {
    if (node.type.name === type) result.push({ type: node.type.name, attrs: node.attrs });
  });
  return result;
}

let editor: Editor | null = null;
afterEach(() => {
  editor?.destroy();
  editor = null;
});

function createEditor(content: string): Editor {
  editor = new Editor({
    extensions: createNoteExtensions({ getPluginSpecs: () => specs }),
    content,
  });
  editor.commands.normalizePluginTags();
  return editor;
}

describe("PluginTag extension", () => {
  it("converts plugin tags in paragraphs into pluginTag block nodes", () => {
    const instance = createEditor("<p>前文 &lt;hello_wasm/&gt; 后文</p>");
    const tags = findNodes(instance, "pluginTag");
    expect(tags).toHaveLength(1);
    expect(tags[0]?.attrs).toMatchObject({
      kind: "hello_wasm",
      kindClose: true,
      content: "",
    });
    expect(instance.getText()).toContain("前文");
    expect(instance.getText()).toContain("后文");
  });

  it("keeps tags inside inline code and code blocks as text", () => {
    const instance = createEditor(
      "<p><code>&lt;hello_wasm/&gt;</code></p><pre><code>&lt;echo_wasm&gt;x&lt;/echo_wasm&gt;</code></pre>",
    );
    expect(findNodes(instance, "pluginTag")).toHaveLength(0);
    expect(instance.getText()).toContain("<hello_wasm/>");
    expect(instance.getText()).toContain("<echo_wasm>x</echo_wasm>");
  });

  it("supports paired tags and exports them back to Markdown", () => {
    const instance = createEditor("<p>&lt;echo_wasm&gt;你好&lt;/echo_wasm&gt;</p>");
    const tags = findNodes(instance, "pluginTag");
    expect(tags).toHaveLength(1);
    expect(tags[0]?.attrs).toMatchObject({
      kind: "echo_wasm",
      kindClose: false,
      content: "你好",
    });
    expect(instance.getMarkdown()).toContain("<echo_wasm>你好</echo_wasm>");
  });

  it("keeps unrecognized raw source and view mode in node attrs", () => {
    editor = new Editor({
      extensions: createNoteExtensions({ getPluginSpecs: () => specs }),
      content: {
        type: "doc",
        content: [
          {
            type: "pluginTag",
            attrs: {
              kind: "hello_wasm",
              content: "",
              kindClose: true,
              index: null,
              rawSource: "<unknown/>",
              viewMode: "source",
            },
          },
        ],
      },
    });
    const tags = findNodes(editor, "pluginTag");
    expect(tags[0]?.attrs).toMatchObject({
      rawSource: "<unknown/>",
      viewMode: "source",
    });
    expect(editor.getMarkdown()).toContain("<unknown/>");
  });
});
