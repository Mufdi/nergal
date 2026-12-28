import { Annotation, Transaction } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

/// Marks a change that shows the text of a store, which the edit listener must not send back.
export const fromStore = Annotation.define<boolean>();

export function applyStoreText(view: EditorView, text: string): void {
  const current = view.state.doc.toString();
  if (current === text) return;
  const shortest = Math.min(current.length, text.length);
  let start = 0;
  while (start < shortest && current[start] === text[start]) start += 1;
  let end = 0;
  while (end < shortest - start && current[current.length - 1 - end] === text[text.length - 1 - end]) end += 1;
  view.dispatch({
    changes: { from: start, to: current.length - end, insert: text.slice(start, text.length - end) },
    // Undo must keep only the edits of the user.
    annotations: [fromStore.of(true), Transaction.addToHistory.of(false)],
  });
}
