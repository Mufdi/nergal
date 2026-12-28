// @vitest-environment happy-dom
import { fireEvent } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { launch } from "@/test/vaultNoteWorld";

let world: Awaited<ReturnType<typeof launch>> | null = null;

beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  vi.restoreAllMocks();
  world?.dispose();
  world = null;
});

async function open(text: string) {
  world = await launch({ "Plan.md": text });
  await world.openNote("Plan.md");
  return world;
}

const readingView = () => document.querySelector<HTMLElement>("[data-saved-doc] [data-scrollable]")!;

/// happy-dom has no layout: the blocks above `firstLine` report that they are scrolled away.
function scrolledTo(firstLine: number) {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const line = Number(this.getAttribute("data-source-line"));
    const bottom = line ? (line < firstLine ? -10 : 10) : 0;
    return { top: 0, bottom, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0, toJSON: () => ({}) } as DOMRect;
  });
}

describe("Frontmatter does not show as a heading", () => {
  it("shows its properties as a block of source, not as a heading", async () => {
    const w = await open("---\ntype: note\ntags: [a, b]\n---\n\n# Title");

    expect(w.reading()!.querySelector("h2")).toBeNull();
    expect(w.reading()!.querySelector("hr")).toBeNull();
    expect(w.reading()!.querySelector("pre")?.textContent).toContain("type: note");
  });
});

// userEvent neither sends the keyCode CodeMirror reads nor skips what `visibility: hidden` takes out of
// the tab order.
function pressShiftTab() {
  const from = document.activeElement as HTMLElement;
  if (!fireEvent.keyDown(from, { key: "Tab", code: "Tab", keyCode: 9, shiftKey: true })) return;
  const stops = [...document.querySelectorAll<HTMLElement>("button, input, textarea, [contenteditable='true']")];
  const before = stops.filter(
    (el) => !el.closest(".invisible") && from.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_PRECEDING,
  );
  before[before.length - 1]?.focus();
}

describe("Keep mine is reachable with the keyboard", () => {
  async function inConflict() {
    const w = await open("old");
    await w.edit();
    await w.run(() => w.view().dispatch({ changes: { from: 3, insert: " mine" }, userEvent: "input.type" }));
    w.outside("Plan.md", "theirs");
    await w.tick(2100);
    const shiftTab = () => w.run(() => pressShiftTab());
    return { w, shiftTab };
  }

  it("reaches Keep mine from the editor with Ctrl+M and Shift+Tab", async () => {
    const { w, shiftTab } = await inConflict();
    await w.run(() => w.view().focus());
    await w.run(() => void fireEvent.keyDown(w.view().contentDOM, { key: "m", code: "KeyM", keyCode: 77, ctrlKey: true }));

    await shiftTab();
    await shiftTab();

    expect(document.activeElement?.textContent).toBe("Keep mine");
  });

  it("reaches Keep mine from the reading view with Shift+Tab", async () => {
    const { w, shiftTab } = await inConflict();
    await w.edit();
    await w.run(() => readingView().focus());

    await shiftTab();
    await shiftTab();

    expect(document.activeElement?.textContent).toBe("Keep mine");
  });
});

describe("The editor opens where the reader was", () => {
  const TEXT = "# One\n\ntwo\n\nthree\n\nfour";

  it("puts the cursor at the first visible block", async () => {
    const w = await open(TEXT);
    scrolledTo(5);

    await w.edit();

    expect(w.cursor()).toBe(TEXT.indexOf("three"));
  });

  it("counts the lines of the frontmatter", async () => {
    const text = "---\ntype: note\n---\n\ntwo\n\nthree";
    const w = await open(text);
    scrolledTo(6);

    await w.edit();

    expect(w.cursor()).toBe(text.indexOf("three"));
  });

  it("starts at the beginning when no block can be told", async () => {
    const w = await open(TEXT);

    await w.edit();

    expect(w.cursor()).toBe(0);
  });

  it("The reading view keeps its position", async () => {
    const w = await open(TEXT);
    await w.run(() => {
      readingView().scrollTop = 120;
      fireEvent.scroll(readingView());
    });

    await w.edit();
    await w.edit();

    expect(readingView().scrollTop).toBe(120);
  });
});
