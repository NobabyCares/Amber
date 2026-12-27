import {
  EditorView,
  Decoration,
  DecorationSet,
  ViewPlugin,
  ViewUpdate,
} from "@codemirror/view";
import { Range } from "@codemirror/state";
import { syntaxTree } from "@codemirror/language";
import { hideMark, shouldShowSource, scanTags } from "./editor_utils";

function hideChildMarks(
  node: any,
  markName: string,
  widgets: Range<Decoration>[],
) {
  let child = node.firstChild;
  while (child) {
    if (child.name === markName) {
      widgets.push(hideMark.range(child.from, child.to));
    }
    child = child.nextSibling;
  }
}

function buildDecorations(view: EditorView): DecorationSet {
  const widgets: Range<Decoration>[] = [];
  const { from, to } = view.viewport;

  syntaxTree(view.state).iterate({
    from,
    to,
    enter: (node) => {
      const name = node.name;
      const nFrom = node.from;
      const nTo = node.to;

      if (name.startsWith("ATXHeading")) {
        if (shouldShowSource(view, nFrom, nTo)) return;
        hideChildMarks(node.node, "HeaderMark", widgets);
        const level = name.slice(-1);
        const lineStart = view.state.doc.lineAt(nFrom).from;
        widgets.push(
          Decoration.line({
            attributes: { class: `cm-heading-${level}` },
          }).range(lineStart),
        );
        return;
      }

      if (name === "StrongEmphasis") {
        if (shouldShowSource(view, nFrom, nTo)) return;
        widgets.push(Decoration.mark({ class: "cm-strong" }).range(nFrom, nTo));
        hideChildMarks(node.node, "EmphasisMark", widgets);
        return;
      }

      if (name === "Emphasis") {
        if (shouldShowSource(view, nFrom, nTo)) return;
        widgets.push(Decoration.mark({ class: "cm-em" }).range(nFrom, nTo));
        hideChildMarks(node.node, "EmphasisMark", widgets);
        return;
      }
    },
  });

  scanTags(view, from, to, widgets);

  return Decoration.set(widgets, true);
}

export const livePreviewPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = buildDecorations(view);
    }

    update(update: ViewUpdate) {
      if (update.docChanged || update.selectionSet || update.viewportChanged) {
        this.decorations = buildDecorations(update.view);
      }
    }
  },
  {
    decorations: (v) => v.decorations,
  },
);
