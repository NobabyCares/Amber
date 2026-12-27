// src/editor/editor_utils.ts
// 保持原有逻辑不变，只需要确保导出的东西是对的
import { EditorView, Decoration } from "@codemirror/view";
import { Range } from "@codemirror/state";
import { pluginRegistry } from "@/plugins/plugin_registry";
import { PluginWidget } from "@/plugins/plugin_widget";

export function isCursorAtEnd(view: EditorView, endPos: number): boolean {
  return view.state.selection.ranges.some(
    (r) => r.from === endPos || r.to === endPos,
  );
}

export function shouldShowSource(
  view: EditorView,
  _startPos: number,
  endPos: number,
): boolean {
  return isCursorAtEnd(view, endPos);
}

export const hideMark = Decoration.replace({});

export function scanTags(
  view: EditorView,
  from: number,
  to: number,
  widgets: Range<Decoration>[],
) {
  const text = view.state.doc.sliceString(from, to);

  const pairRe = /<([a-zA-Z][a-zA-Z0-9_]*)\s*>([\s\S]*?)<\/\1\s*>/g;
  let m: RegExpExecArray | null;
  const consumed: Array<[number, number]> = [];

  while ((m = pairRe.exec(text)) !== null) {
    const [full, kind, inner] = m;
    const startPos = from + m.index;
    const endPos = startPos + full.length;
    consumed.push([startPos, endPos]);

    const entry = pluginRegistry.get(kind);
    if (!entry || entry.kind_close !== false) continue;
    if (shouldShowSource(view, startPos, endPos)) continue;

    const isMultiLine = full.includes("\n");

    if (!isMultiLine) {
      widgets.push(hideMark.range(startPos, endPos));
      widgets.push(
        Decoration.widget({
          // 传入 startPos 和 endPos 方便 Widget 自己判断
          widget: new PluginWidget(kind, inner, { startPos, endPos }),
          side: 1,
        }).range(endPos),
      );
    } else {
      const endLine = view.state.doc.lineAt(endPos);
      const hasNextLine = endLine.to < view.state.doc.length;
      const insertPos = hasNextLine
        ? view.state.doc.lineAt(endLine.to + 1).from
        : endLine.to;

      widgets.push(
        Decoration.widget({
          widget: new PluginWidget(kind, inner, { block: true, startPos, endPos }),
          side: -1,
        }).range(insertPos),
      );

      widgets.push(
        Decoration.line({
          attributes: { class: "cm-plugin-block-line" },
        }).range(hasNextLine ? insertPos : endLine.from),
      );
    }
  }

  const selfRe = /<([a-zA-Z][a-zA-Z0-9_]*)\s*\/>/g;
  while ((m = selfRe.exec(text)) !== null) {
    const [full, kind] = m;
    const startPos = from + m.index;
    const endPos = startPos + full.length;

    if (consumed.some(([s, e]) => startPos >= s && endPos <= e)) continue;

    const entry = pluginRegistry.get(kind);
    if (!entry || entry.kind_close !== true) continue;
    if (shouldShowSource(view, startPos, endPos)) continue;

    widgets.push(hideMark.range(startPos, endPos));
    widgets.push(
      Decoration.widget({
        widget: new PluginWidget(kind, "", { startPos, endPos }),
        side: 1,
      }).range(endPos),
    );
  }
}
