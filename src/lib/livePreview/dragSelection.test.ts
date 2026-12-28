// @vitest-environment happy-dom
import { EditorSelection } from "@codemirror/state";
import { fireEvent } from "@testing-library/react";
import { expect, it } from "vitest";
import { cursorOnLine, mount, pressAt } from "./harness";

function dragged(doc: string, anchor: number, head: number, press: MouseEventInit = {}) {
  const { view, errors } = mount(doc);
  cursorOnLine(view, view.state.doc.lines);
  const target = pressAt(view, anchor, press);
  view.dispatch({ selection: EditorSelection.range(anchor, head), userEvent: "select.pointer" });
  fireEvent.mouseUp(target, { button: 0 });
  expect(errors).toEqual([]);
  const { main } = view.state.selection;
  return { text: view.state.sliceDoc(main.from, main.to), backwards: main.head < main.anchor };
}

it.each([
  ["a heading", "## Title\n\nend", 3, 8, "## Title"],
  ["a heading, backwards", "## Title\n\nend", 8, 3, "## Title"],
  ["a bold line", "**bold**\n\nend", 2, 6, "**bold**"],
  ["a quote with a bold word", "> **a** b\n\nend", 4, 9, "> **a** b"],
  ["two lines", "## One\n## Two\n\nend", 3, 13, "## One\n## Two"],
])("A drag over a whole line takes its hidden symbols: %s", (_name, doc, anchor, head, text) => {
  expect(dragged(doc, anchor, head)).toEqual({ text, backwards: head < anchor });
});

it.each([
  ["the middle of a line", "## A title\n\nend", 5, 10, "title"],
  ["a bold word inside a line", "a **b** c\n\nend", 4, 5, "b"],
  ["the text after a bullet", "- item\n\nend", 1, 6, " item"],
])("A drag inside a line stays as it is: %s", (_name, doc, anchor, head, text) => {
  expect(dragged(doc, anchor, head).text).toBe(text);
});

it("A double click takes only the word", () => {
  expect(dragged("## Title\n\nend", 3, 8, { detail: 2 }).text).toBe("Title");
});
