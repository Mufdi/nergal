import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { linkAtCell, type LinkSpan } from "./linkDetect";
import { cellInSpans, hoverAfter, hoverNeedsRefresh, hyperlinkRun, resolveHover, spanRows } from "./linkHover";

function cell(ch: string, hyperlink: string | null = null): CellSnapshot {
  return { ch, fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink };
}

const A = "https://a.test/";
const B = "https://b.test/";

describe("hyperlinkRun", () => {
  it("returns the inclusive run around a column in the middle of a row", () => {
    const cells = [cell("x"), cell("l", A), cell("i", A), cell("n", A), cell("y")];
    expect(hyperlinkRun(cells, 2)).toEqual({ startCol: 1, endCol: 3 });
  });

  it("Two adjacent links with different URIs underline separately", () => {
    const cells = [cell("a", A), cell("b", A), cell("c", B), cell("d", B)];
    expect(hyperlinkRun(cells, 1)).toEqual({ startCol: 0, endCol: 1 });
    expect(hyperlinkRun(cells, 2)).toEqual({ startCol: 2, endCol: 3 });
  });

  it("handles a run that touches column 0 and one that touches the last column", () => {
    expect(hyperlinkRun([cell("a", A), cell("b", A), cell("c")], 0)).toEqual({ startCol: 0, endCol: 1 });
    expect(hyperlinkRun([cell("c"), cell("a", A), cell("b", A)], 2)).toEqual({ startCol: 1, endCol: 2 });
  });

  it("Hover on the right half of a wide character", () => {
    const cells = [
      cell("✅", A),
      cell("", A),
      cell(" ", A),
      cell("P", A),
      cell("R", A),
      cell(" ", A),
      cell("#", A),
      cell("1", A),
      cell("2", A),
      cell("z"),
    ];
    expect(hyperlinkRun(cells, 1)).toEqual({ startCol: 0, endCol: 8 });
  });

  it("returns null for a cell without a link", () => {
    expect(hyperlinkRun([cell("a"), cell("b", A)], 0)).toBeNull();
  });
});

describe("cellInSpans and spanRows", () => {
  const spans: LinkSpan[] = [
    { row: 2, startCol: 3, endCol: 5 },
    { row: 3, startCol: 0, endCol: 1 },
  ];

  it("tests membership per row and inclusive column", () => {
    expect(cellInSpans(spans, 2, 3)).toBe(true);
    expect(cellInSpans(spans, 2, 5)).toBe(true);
    expect(cellInSpans(spans, 2, 6)).toBe(false);
    expect(cellInSpans(spans, 3, 0)).toBe(true);
    expect(cellInSpans(spans, 4, 0)).toBe(false);
    expect(cellInSpans(null, 2, 3)).toBe(false);
  });

  it("lists the distinct rows to repaint in ascending order", () => {
    expect(spanRows([...spans, { row: 2, startCol: 9, endCol: 9 }])).toEqual([2, 3]);
    expect(spanRows(null)).toEqual([]);
  });
});

describe("hoverNeedsRefresh", () => {
  const spans: LinkSpan[] = [{ row: 4, startCol: 0, endCol: 3 }];
  const chain = { first: 4, last: 6 };
  const base = { spans, chain, touchedRows: [] as number[], scrollChanged: false, isDragging: false };

  it.each([
    ["a touched row inside the spans", { touchedRows: [4] }, true],
    ["a touched row inside the wrapped chain", { touchedRows: [6] }, true],
    ["a scroll change", { scrollChanged: true }, true],
    ["a touched row elsewhere", { touchedRows: [9] }, false],
    ["no change", {}, false],
    ["a touched row while dragging", { touchedRows: [4], isDragging: true }, false],
    ["a scroll change while dragging", { scrollChanged: true, isDragging: true }, false],
  ])("returns the expected answer for %s", (_label, over, expected) => {
    expect(hoverNeedsRefresh({ ...base, ...over })).toBe(expected);
  });
});

describe("resolveHover", () => {
  const cellAt = { row: 1, col: 2 };
  const spans: LinkSpan[] = [{ row: 1, startCol: 0, endCol: 9 }];
  const path = { kind: "path" as const, spans };
  const url = { kind: "url" as const, spans };
  const none = { cell: cellAt, osc8: null };

  it("returns no spans for a path the resolver did not find (missing, outside or a directory)", () => {
    expect(resolveHover({ ...none, ctrl: true, detected: path, cacheState: "miss" })).toEqual([]);
  });

  it("returns the spans for a resolved path while Ctrl is held", () => {
    expect(resolveHover({ ...none, ctrl: true, detected: path, cacheState: "hit" })).toEqual(spans);
  });

  it("returns the URL span only with Ctrl held", () => {
    expect(resolveHover({ ...none, ctrl: false, detected: url, cacheState: "unknown" })).toEqual([]);
    expect(resolveHover({ ...none, ctrl: true, detected: url, cacheState: "unknown" })).toEqual(spans);
  });

  it("Ctrl pressed while the pointer rests", () => {
    const before = resolveHover({ ...none, ctrl: false, detected: path, cacheState: "hit" });
    const after = resolveHover({ ...none, ctrl: true, detected: path, cacheState: "hit" });
    expect([before, after]).toEqual([[], spans]);
  });

  it("shows an OSC 8 run without Ctrl", () => {
    const run: LinkSpan[] = [{ row: 1, startCol: 4, endCol: 8 }];
    expect(resolveHover({ cell: cellAt, osc8: run, ctrl: false, detected: null, cacheState: "unknown" })).toEqual(run);
  });
});

describe("hoverAfter", () => {
  it.each(["margin", "mousedown", "drag-start", "mouseleave", "blur"] as const)("clears the hover on %s", (event) => {
    expect(hoverAfter(event).hover).toBe("clear");
  });

  it("keeps the hover while the pointer moves between cells", () => {
    expect(hoverAfter("mousemove-cell")).toEqual({ hover: "keep", clearPointer: false, forceCtrlFalse: false });
  });

  it.each(["margin", "mouseleave"] as const)("also forgets the pointer on %s", (event) => {
    expect(hoverAfter(event)).toEqual({ hover: "clear", clearPointer: true, forceCtrlFalse: false });
  });

  it("Ctrl released while the window was away", () => {
    expect(hoverAfter("blur")).toEqual({ hover: "clear", clearPointer: true, forceCtrlFalse: true });
  });
});

describe("hover scenarios", () => {
  const rowOfText = (text: string, link: [number, number] | null = null) =>
    Array.from(text).map((ch, i) => cell(ch, link && i >= link[0] && i <= link[1] ? A : null));
  const rest = (cellAt: { row: number; col: number }, osc8: LinkSpan[] | null) =>
    resolveHover({ cell: cellAt, osc8, ctrl: false, detected: null, cacheState: "unknown" });

  it("Hyperlinked cell renders underlined", () => {
    const cells = rowOfText("go docs", [3, 6]);
    const run = hyperlinkRun(cells, 4);
    expect(run).toEqual({ startCol: 3, endCol: 6 });
    const spans = [{ row: 0, ...run! }];
    expect(cellInSpans(null, 0, 4)).toBe(false);
    expect(cellInSpans(rest({ row: 0, col: 4 }, spans), 0, 4)).toBe(true);
  });

  it("Hover underlines the whole link run", () => {
    const grid = [[], [], [], rowOfText("see docs here", [4, 7])];
    const run = hyperlinkRun(grid[3], 5)!;
    const spans = rest({ row: 3, col: 5 }, [{ row: 3, ...run }]);
    expect(spans).toEqual([{ row: 3, startCol: 4, endCol: 7 }]);
    expect([3, 4, 5, 6, 7, 8].map((col) => cellInSpans(spans, 3, col))).toEqual([false, true, true, true, true, false]);
  });

  it("Leaving the link clears the underline", () => {
    const cells = rowOfText("ab c", [0, 1]);
    const hovered = rest({ row: 0, col: 0 }, [{ row: 0, ...hyperlinkRun(cells, 0)! }]);
    expect(hovered).toHaveLength(1);
    expect(hyperlinkRun(cells, 3)).toBeNull();
    expect(rest({ row: 0, col: 3 }, null)).toEqual([]);
  });

  it("URL under Ctrl hover", () => {
    const text = "docs: https://example.com/a?b=1, ok";
    const grid = [[], [], rowOfText(text)];
    const detected = linkAtCell(grid, [false, false, false], 2, text.indexOf("example") + 1);
    expect(detected?.text).toBe("https://example.com/a?b=1");
    const spans = resolveHover({ cell: { row: 2, col: 12 }, ctrl: true, osc8: null, detected, cacheState: "unknown" });
    const start = text.indexOf("https");
    const end = start + "https://example.com/a?b=1".length - 1;
    expect(spans).toEqual([{ row: 2, startCol: start, endCol: end }]);
    expect(cellInSpans(spans, 2, end + 1)).toBe(false);
  });

  it("No Ctrl, no link", () => {
    const grid = [[], [], rowOfText("https://example.com")];
    const detected = linkAtCell(grid, [false, false, false], 2, 4);
    expect(detected).not.toBeNull();
    expect(resolveHover({ cell: { row: 2, col: 4 }, ctrl: false, osc8: null, detected, cacheState: "unknown" })).toEqual([]);
  });

  it("Output moves under a resting pointer", () => {
    const text = "https://a.test";
    const grid = [rowOfText(text)];
    const detected = linkAtCell(grid, [false], 0, 4);
    const spans = resolveHover({ cell: { row: 0, col: 4 }, ctrl: true, osc8: null, detected, cacheState: "unknown" });
    expect(spans).toHaveLength(1);
    const base = { spans, chain: { first: 0, last: 0 }, touchedRows: [] as number[], scrollChanged: false, isDragging: false };
    expect(hoverNeedsRefresh({ ...base, touchedRows: [0] })).toBe(true);
    expect(hoverNeedsRefresh({ ...base, scrollChanged: true })).toBe(true);

    const replaced = [rowOfText("plain words here")];
    const now = linkAtCell(replaced, [false], 0, 4);
    expect(now).toBeNull();
    expect(resolveHover({ cell: { row: 0, col: 4 }, ctrl: true, osc8: null, detected: now, cacheState: "unknown" })).toEqual([]);
  });

  it("Hover clears on every exit", () => {
    for (const event of ["margin", "mousedown", "drag-start"] as const) {
      expect(hoverAfter(event).hover).toBe("clear");
    }
    expect(hoverAfter("margin").clearPointer).toBe(true);
    const spans: LinkSpan[] = [{ row: 4, startCol: 0, endCol: 3 }];
    const streaming = { spans, chain: { first: 4, last: 4 }, touchedRows: [4], scrollChanged: true, isDragging: true };
    expect(hoverNeedsRefresh(streaming)).toBe(false);
  });
});
