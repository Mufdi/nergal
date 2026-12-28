import { EditorSelection, EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { fireEvent } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import { livePreview, previewMarkdown } from ".";

const dispatch = Document.prototype.dispatchEvent;
const views: EditorView[] = [];

// happy-dom fires `selectionchange` inside the call that moved the selection, which re-enters
// CodeMirror mid-update.
document.dispatchEvent = (event: Event) =>
  event.type === "selectionchange" ? true : dispatch.call(document, event);

afterEach(() => {
  for (const view of views.splice(0)) {
    view.destroy();
    view.dom.remove();
  }
});

export const live = () => [previewMarkdown(), livePreview()];

export function mount(doc: string, extensions: Extension = live()) {
  // CodeMirror swallows what a plugin throws and turns the plugin off, so a test has to collect it.
  const errors: unknown[] = [];
  const changes: string[] = [];
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({
      doc,
      extensions: [
        extensions,
        EditorView.exceptionSink.of((error) => errors.push(error)),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) changes.push(update.state.doc.toString());
        }),
      ],
    }),
  });
  views.push(view);
  view.focus();
  return { view, errors, changes };
}

export const lines = (view: EditorView) => [...view.contentDOM.querySelectorAll<HTMLElement>(".cm-line")];

export const texts = (view: EditorView) => lines(view).map((line) => line.textContent);

export const styled = (view: EditorView, name: string) =>
  [...view.contentDOM.querySelectorAll<HTMLElement>(`.cm-lp-${name}`)].map((el) => el.textContent);

export function cursorOnLine(view: EditorView, number: number) {
  view.dispatch({ selection: EditorSelection.cursor(view.state.doc.line(number).from) });
}

export function type(view: EditorView, insert: string) {
  view.dispatch({ ...view.state.replaceSelection(insert), userEvent: "input.type" });
}

/** happy-dom has no layout, so the pointer position is given as a place in the text. */
export function pressAt(view: EditorView, pos: number, init: MouseEventInit = {}) {
  vi.spyOn(view, "posAtCoords").mockReturnValue(pos);
  vi.spyOn(view, "posAndSideAtCoords").mockReturnValue({ pos, assoc: 1 });
  const { node } = view.domAtPos(pos, 1);
  const target = node instanceof HTMLElement ? node : node.parentElement!;
  fireEvent.mouseDown(target, { button: 0, buttons: 1, detail: 1, ...init });
  return target;
}

export function clickAt(view: EditorView, pos: number, init: MouseEventInit = {}) {
  const target = pressAt(view, pos, init);
  fireEvent.mouseUp(target, { button: 0, ...init });
  fireEvent.click(target, { button: 0, detail: 1, ...init });
}
