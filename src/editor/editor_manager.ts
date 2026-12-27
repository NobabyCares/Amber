import { EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { livePreviewPlugin } from "./live_preview";

import "./style.css";

export function createEditor(parent: HTMLElement, initialDoc: string) {
  const state = EditorState.create({
    doc: initialDoc,
    extensions: [
      history(),
      markdown(),
      livePreviewPlugin, // ✅ 自己写的 Live Preview
      keymap.of([...defaultKeymap, ...historyKeymap]),
      EditorView.lineWrapping,
    ],
  });

  return new EditorView({ state, parent });
}
