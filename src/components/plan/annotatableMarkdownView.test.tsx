// @vitest-environment happy-dom
import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AnnotatableMarkdownView } from "./AnnotatableMarkdownView";

vi.mock("@/lib/tauri", () => ({
  invoke: () => Promise.resolve(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

afterEach(() => {
  window.getSelection()?.removeAllRanges();
  cleanup();
});

function selectParagraph(container: HTMLElement) {
  const text = container.querySelector("p")?.firstChild;
  if (!text) throw new Error("no paragraph text");
  const range = document.createRange();
  range.setStart(text, 0);
  range.setEnd(text, 5);
  const selection = window.getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
  fireEvent.mouseUp(text.parentElement as HTMLElement);
}

const marks = (container: HTMLElement) => container.querySelectorAll("mark").length;

describe("annotating a markdown document", () => {
  it("highlights a selection in annotation mode and stops when the mode ends", () => {
    const { container, rerender } = render(<AnnotatableMarkdownView content="Alpha bravo" annotationMode />);
    rerender(<AnnotatableMarkdownView content="Alpha bravo" annotationMode={false} />);
    selectParagraph(container);
    expect(marks(container)).toBe(0);
    rerender(<AnnotatableMarkdownView content="Alpha bravo" annotationMode />);
    selectParagraph(container);
    expect(marks(container)).toBe(1);
  });

  it("keeps highlighting after the document changes", () => {
    const { container, rerender } = render(<AnnotatableMarkdownView content="Alpha bravo" annotationMode />);
    rerender(<AnnotatableMarkdownView content="Delta echo" annotationMode />);
    selectParagraph(container);
    expect(marks(container)).toBe(1);
  });

  it("ignores a click on an empty table cell", () => {
    const failed = vi.fn((event: ErrorEvent) => event.preventDefault());
    window.addEventListener("error", failed);
    const { container } = render(<AnnotatableMarkdownView content={"| a | b |\n|---|---|\n| | x |"} annotationMode />);
    const cell = container.querySelector("td") as HTMLElement;
    fireEvent.click(cell);
    window.removeEventListener("error", failed);
    expect(failed).not.toHaveBeenCalled();
    expect(cell.hasAttribute("data-pinpoint-active")).toBe(false);
  });
});
