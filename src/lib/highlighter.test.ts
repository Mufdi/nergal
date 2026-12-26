// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import { createHighlighter } from "@/lib/highlighter";

const HTML =
  "<h1>Title here</h1><p>Alpha <strong>bravo charlie</strong> delta</p><ul><li>one two</li><li>three <code>four</code> five</li></ul>";

// Positions written by web-highlighter 0.7.4, as annotations on disk still hold them.
const SAVED = [
  { start: ["H1", 0, 0], end: ["H1", 0, 5], marks: "Title" },
  { start: ["P", 0, 2], end: ["STRONG", 0, 5], marks: "pha |bravo" },
  { start: ["STRONG", 0, 6], end: ["P", 0, 23], marks: "charlie| del" },
  { start: ["LI", 0, 0], end: ["CODE", 0, 4], marks: "one two|three |four" },
] as const;

const meta = ([parentTagName, parentIndex, textOffset]: readonly [string, number, number]) => ({
  parentTagName,
  parentIndex,
  textOffset,
});

function mount() {
  const root = document.createElement("div");
  root.innerHTML = HTML;
  document.body.replaceChildren(root);
  return root;
}

describe("highlighter", () => {
  it.each(SAVED)("restores a saved highlight at $marks", ({ start, end, marks }) => {
    const highlighter = createHighlighter(mount());
    highlighter.fromStore(meta(start), meta(end), "", "saved");
    expect(highlighter.getDoms("saved").map((el) => el.textContent).join("|")).toBe(marks);
    highlighter.dispose();
  });

  it("stops listening for selections through stop()", () => {
    const root = mount();
    const removed = vi.spyOn(root, "removeEventListener");
    const highlighter = createHighlighter(root);
    highlighter.run();
    highlighter.stop();
    expect(removed).toHaveBeenCalled();
    highlighter.dispose();
  });
});
