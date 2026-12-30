/**
 * 插件标签语法解析（纯函数，供 Markdown 转换、编辑器实时识别与测试共用）。
 *
 * 约定：
 * - `kind_close = true`：`<kind/>`
 * - `kind_close = false`：`<kind>内容</kind>`
 * - 代码块、缩进代码块和行内代码中的内容不会被识别为标签。
 */

export const PLUGIN_KIND_PATTERN = /^[A-Za-z0-9_-]+$/;

export interface PluginKindSpec {
  kind: string;
  kindClose: boolean;
}

export interface PluginTagMatch {
  /** 匹配在原文中的起始 offset（含） */
  start: number;
  /** 匹配在原文中的结束 offset（不含） */
  end: number;
  kind: string;
  kindClose: boolean;
  /** kind_close=false 时标签中间的原样文本 */
  content: string;
  /** 原文中的标签文本 */
  source: string;
}

export interface PluginTagValue {
  kind: string;
  kindClose: boolean;
  content: string;
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** 同 kind 以先出现的配置为准；更长的 kind 优先匹配，避免前缀干扰。 */
export function normalizePluginKindSpecs(
  specs: Iterable<PluginKindSpec>,
): PluginKindSpec[] {
  const seen = new Map<string, PluginKindSpec>();
  for (const spec of specs) {
    if (!PLUGIN_KIND_PATTERN.test(spec.kind)) continue;
    if (!seen.has(spec.kind)) {
      seen.set(spec.kind, { kind: spec.kind, kindClose: spec.kindClose });
    }
  }
  return [...seen.values()].sort(
    (a, b) => b.kind.length - a.kind.length || a.kind.localeCompare(b.kind),
  );
}

/** 在一段纯文本中寻找完整标签；不处理代码语境。 */
export function findPluginTagsInText(
  text: string,
  specs: Iterable<PluginKindSpec>,
): PluginTagMatch[] {
  const normalized = normalizePluginKindSpecs(specs);
  if (!text || !normalized.length) return [];

  const selfKinds = normalized
    .filter((spec) => spec.kindClose)
    .map((spec) => escapeRegExp(spec.kind));
  const pairedKinds = normalized
    .filter((spec) => !spec.kindClose)
    .map((spec) => escapeRegExp(spec.kind));

  const found: PluginTagMatch[] = [];

  if (selfKinds.length) {
    const re = new RegExp(`<(${selfKinds.join("|")})/>`, "g");
    for (const match of text.matchAll(re)) {
      const kind = match[1] ?? "";
      const start = match.index ?? 0;
      found.push({
        start,
        end: start + match[0].length,
        kind,
        kindClose: true,
        content: "",
        source: match[0],
      });
    }
  }

  if (pairedKinds.length) {
    const re = new RegExp(`<(${pairedKinds.join("|")})>([\\s\\S]*?)<\\/\\1>`, "g");
    for (const match of text.matchAll(re)) {
      const kind = match[1] ?? "";
      const content = match[2] ?? "";
      const start = match.index ?? 0;
      found.push({
        start,
        end: start + match[0].length,
        kind,
        kindClose: false,
        content,
        source: match[0],
      });
    }
  }

  found.sort((a, b) => a.start - b.start || b.end - a.end);
  const result: PluginTagMatch[] = [];
  let lastEnd = -1;
  for (const match of found) {
    // 外层成对标签优先于其内部嵌套标签，内容按原文交给插件处理
    if (match.start < lastEnd) continue;
    result.push(match);
    lastEnd = match.end;
  }
  return result;
}

export function formatPluginTagSource(tag: PluginTagValue): string {
  if (tag.kindClose) return `<${tag.kind}/>`;
  return `<${tag.kind}>${tag.content}</${tag.kind}>`;
}

/** 解析单独的标签源码（无前后文本），用于节点内源码编辑。 */
export function parsePluginTagSource(
  source: string,
  specs: Iterable<PluginKindSpec>,
): PluginTagMatch | null {
  const trimmed = source.trim();
  if (!trimmed) return null;
  const matches = findPluginTagsInText(trimmed, specs);
  if (matches.length !== 1) return null;
  const match = matches[0];
  if (!match || match.start !== 0 || match.end !== trimmed.length) return null;
  return match;
}

interface TextLine {
  start: number;
  /** 不含行尾的结束位置 */
  end: number;
  /** 含行尾的下一行起始位置 */
  nextStart: number;
}

function iterateLines(text: string): TextLine[] {
  const lines: TextLine[] = [];
  let start = 0;
  while (start < text.length) {
    let cursor = start;
    while (cursor < text.length && text[cursor] !== "\n") cursor += 1;
    let end = cursor;
    if (end > start && text[end - 1] === "\r") end -= 1;
    const nextStart = cursor < text.length ? cursor + 1 : text.length;
    lines.push({ start, end, nextStart });
    if (cursor >= text.length) break;
    start = cursor + 1;
  }
  return lines;
}

function maskRange(masked: Uint8Array, start: number, end: number) {
  for (let i = start; i < end && i < masked.length; i += 1) masked[i] = 1;
}

function maskInlineCode(
  line: string,
  offset: number,
  masked: Uint8Array,
): void {
  let i = 0;
  while (i < line.length) {
    if (line[i] !== "`") {
      i += 1;
      continue;
    }
    let runLength = 1;
    while (line[i + runLength] === "`") runLength += 1;

    let search = i + runLength;
    let closing = -1;
    while (search < line.length) {
      if (line[search] !== "`") {
        search += 1;
        continue;
      }
      let closeRun = 1;
      while (line[search + closeRun] === "`") closeRun += 1;
      if (closeRun === runLength) {
        closing = search;
        break;
      }
      search += closeRun;
    }

    if (closing < 0) {
      i += runLength;
      continue;
    }
    maskRange(masked, offset + i, offset + closing + runLength);
    i = closing + runLength;
  }
}

function buildCodeMask(markdown: string): Uint8Array {
  const masked = new Uint8Array(markdown.length);
  let fence: { char: string; length: number } | null = null;
  let previousBlank = true;
  let inIndentedCode = false;

  for (const line of iterateLines(markdown)) {
    const raw = markdown.slice(line.start, line.end);

    if (fence) {
      maskRange(masked, line.start, line.nextStart);
      const close = raw.match(/^ {0,3}(`+|~+)\s*$/);
      if (
        close &&
        close[1] &&
        close[1][0] === fence.char &&
        close[1].length >= fence.length
      ) {
        fence = null;
      }
      previousBlank = false;
      inIndentedCode = false;
      continue;
    }

    const open = raw.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    if (open && open[1]) {
      const marker = open[1];
      const info = open[2] ?? "";
      // CommonMark：反引号围栏的 info string 不能包含反引号
      if (marker[0] === "~" || !info.includes("`")) {
        fence = { char: marker[0] ?? "`", length: marker.length };
        maskRange(masked, line.start, line.nextStart);
        previousBlank = false;
        inIndentedCode = false;
        continue;
      }
    }

    if (/^( {4}|\t)/.test(raw) && (previousBlank || inIndentedCode)) {
      maskRange(masked, line.start, line.nextStart);
      inIndentedCode = true;
      previousBlank = false;
      continue;
    }

    if (raw.trim() === "") {
      previousBlank = true;
      continue;
    }

    previousBlank = false;
    inIndentedCode = false;
    maskInlineCode(raw, line.start, masked);
  }

  return masked;
}

/** 在 Markdown 全文中寻找插件标签，自动跳过代码块与行内代码。 */
export function findMarkdownPluginTags(
  markdown: string,
  specs: Iterable<PluginKindSpec>,
): PluginTagMatch[] {
  const normalized = normalizePluginKindSpecs(specs);
  if (!markdown || !normalized.length) return [];

  const masked = buildCodeMask(markdown);
  const result: PluginTagMatch[] = [];
  let intervalStart = -1;

  const flush = (end: number) => {
    if (intervalStart < 0) return;
    const segment = markdown.slice(intervalStart, end);
    for (const match of findPluginTagsInText(segment, normalized)) {
      result.push({
        ...match,
        start: match.start + intervalStart,
        end: match.end + intervalStart,
      });
    }
    intervalStart = -1;
  };

  for (let i = 0; i < masked.length; i += 1) {
    if (!masked[i]) {
      if (intervalStart < 0) intervalStart = i;
    } else {
      flush(i);
    }
  }
  flush(masked.length);

  result.sort((a, b) => a.start - b.start);
  return result;
}
