import { MarkdownManager } from "@tiptap/markdown";
import type { JSONContent } from "@tiptap/core";
import { createNoteExtensions } from "./extensions";
import {
  findMarkdownPluginTags,
  type PluginKindSpec,
  type PluginTagMatch,
} from "@/plugins/tagSyntax";

export interface MarkdownConvertOptions {
  /** 当前已安装插件列表对应的标签规则；未列出的 kind 不会转成插件节点 */
  pluginSpecs?: readonly PluginKindSpec[];
}

const markdownManager = new MarkdownManager({
  extensions: createNoteExtensions(),
});

export function createEmptyDocument(): JSONContent {
  return { type: "doc", content: [{ type: "paragraph" }] };
}

interface PlaceholderResult {
  text: string;
  tokens: Map<string, PluginTagMatch>;
}

function replaceTagsWithPlaceholders(
  markdown: string,
  tags: PluginTagMatch[],
): PlaceholderResult {
  const tokens = new Map<string, PluginTagMatch>();
  if (!tags.length) return { text: markdown, tokens };

  let prefix = "AMBERPLUGINTAGPLACEHOLDER";
  while (markdown.includes(prefix)) prefix += "X";

  let transformed = markdown;
  for (let i = tags.length - 1; i >= 0; i -= 1) {
    const tag = tags[i];
    if (!tag) continue;
    const token = `${prefix}${i}END`;
    tokens.set(token, tag);

    let start = tag.start;
    let end = tag.end;
    // 吃掉标签同一行两侧的空格，避免拆成段落时留下孤立空白
    while (start > 0 && (transformed[start - 1] === " " || transformed[start - 1] === "\t")) {
      start -= 1;
    }
    while (end < transformed.length && (transformed[end] === " " || transformed[end] === "\t")) {
      end += 1;
    }
    transformed =
      transformed.slice(0, start) +
      `\n\n${token}\n\n` +
      transformed.slice(end);
  }
  return { text: transformed, tokens };
}

function paragraphPlaceholderToken(
  node: JSONContent,
  tokens: Map<string, PluginTagMatch>,
): string | null {
  if (node.type !== "paragraph" || !node.content || node.content.length !== 1) {
    return null;
  }
  const only = node.content[0];
  if (!only || only.type !== "text" || only.marks?.length) return null;
  const text = (only.text ?? "").trim();
  return tokens.has(text) ? text : null;
}

function replacePlaceholderNodes(
  node: JSONContent,
  tokens: Map<string, PluginTagMatch>,
): JSONContent {
  if (!node.content) return { ...node };
  const nextContent: JSONContent[] = [];
  for (const child of node.content) {
    const token = paragraphPlaceholderToken(child, tokens);
    if (token) {
      const tag = tokens.get(token);
      if (tag) {
        nextContent.push({
          type: "pluginTag",
          attrs: {
            kind: tag.kind,
            content: tag.content,
            kindClose: tag.kindClose,
            index: null,
          },
        });
        continue;
      }
    }
    nextContent.push(replacePlaceholderNodes(child, tokens));
  }
  return { ...node, content: nextContent };
}

/** Markdown -> Tiptap JSON。 */
export function markdownToTiptapJson(
  markdown: string,
  options: MarkdownConvertOptions = {},
): JSONContent {
  const source = (markdown ?? "").replace(/\r\n?/g, "\n");
  if (!source.trim()) return createEmptyDocument();

  const specs = options.pluginSpecs ?? [];
  const tags = findMarkdownPluginTags(source, specs);
  const { text, tokens } = replaceTagsWithPlaceholders(source, tags);
  const parsed = markdownManager.parse(text);
  const doc: JSONContent =
    parsed.type === "doc"
      ? parsed
      : { type: "doc", content: [parsed] };
  const withTags = replacePlaceholderNodes(doc, tokens);
  if (!withTags.content?.length) {
    return createEmptyDocument();
  }
  return withTags;
}

/** Tiptap JSON -> Markdown。节点属性中的实例选择不会写入标签语法。 */
export function tiptapJsonToMarkdown(doc: JSONContent): string {
  if (!doc) return "";
  return markdownManager.serialize(doc);
}

/** 判断字符串是否已经是 Tiptap JSON 文档对象。 */
export function isTiptapJsonDocument(value: unknown): value is JSONContent {
  return (
    typeof value === "object" &&
    value !== null &&
    !Array.isArray(value) &&
    typeof (value as { type?: unknown }).type === "string"
  );
}
