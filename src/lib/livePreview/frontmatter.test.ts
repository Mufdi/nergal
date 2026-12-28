// @vitest-environment happy-dom
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { afterEach, describe, expect, it } from "vitest";
import { frontmatterSource, livePreview, previewMarkdown } from "@/lib/livePreview";

let view: EditorView | null = null;

afterEach(() => {
  view?.destroy();
  view = null;
});

function lines(doc: string, frontmatter = true) {
  view = new EditorView({
    state: EditorState.create({
      doc,
      selection: { anchor: doc.length },
      extensions: [previewMarkdown(), livePreview({ frontmatter }), frontmatterSource],
    }),
    parent: document.body,
  });
  return [...view.contentDOM.querySelectorAll(".cm-line")].map((line) => ({
    text: line.textContent,
    source: line.classList.contains("cm-lp-frontmatter"),
  }));
}

describe("A frontmatter block in the editor", () => {
  it("keeps links and lists inside it as typed", () => {
    const shown = lines('---\nup: "[[Home]]"\ntags:\n- a\n---\n- b');

    expect(shown.map((line) => line.text)).toEqual(["---", 'up: "[[Home]]"', "tags:", "- a", "---", "- b"]);
    expect(shown.map((line) => line.source)).toEqual([true, true, true, true, true, false]);
  });

  it("is only read at the start of the note", () => {
    const shown = lines("text\n\n---\n**a**\n---\nend");

    expect(shown.some((line) => line.source)).toBe(false);
    expect(shown[3].text).toBe("a");
  });

  it("is decorated like any text without the option", () => {
    expect(lines("---\n**a**\n\nend", false)[1].text).toBe("a");
  });
});
