import { Annotation, Transaction } from "@codemirror/state";
import { isolateHistory } from "@codemirror/commands";
import type { EditorView } from "@codemirror/view";

/// Marks a change that shows the text of a store, which the edit listener must not send back.
export const fromStore = Annotation.define<boolean>();

/// `undoable`: the user chose this text over their own, so one undo must bring theirs back.
export function applyStoreText(view: EditorView, text: string, undoable = false): void {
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
    annotations: [fromStore.of(true), undoable ? isolateHistory.of("full") : Transaction.addToHistory.of(false)],
  });
}
