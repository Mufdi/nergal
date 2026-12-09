import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import type { LinkSpan } from "./linkDetect";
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

  it("splits two adjacent runs with different URIs", () => {
    const cells = [cell("a", A), cell("b", A), cell("c", B), cell("d", B)];
    expect(hyperlinkRun(cells, 1)).toEqual({ startCol: 0, endCol: 1 });
    expect(hyperlinkRun(cells, 2)).toEqual({ startCol: 2, endCol: 3 });
  });

  it("handles a run that touches column 0 and one that touches the last column", () => {
    expect(hyperlinkRun([cell("a", A), cell("b", A), cell("c")], 0)).toEqual({ startCol: 0, endCol: 1 });
    expect(hyperlinkRun([cell("c"), cell("a", A), cell("b", A)], 2)).toEqual({ startCol: 1, endCol: 2 });
  });

  it("keeps a wide cell and its continuation in one run and finds it from the continuation", () => {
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

  it("flips from nothing to the spans when Ctrl is pressed at rest on the same cell", () => {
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

  it("forgets the pointer and drops Ctrl on blur", () => {
    expect(hoverAfter("blur")).toEqual({ hover: "clear", clearPointer: true, forceCtrlFalse: true });
  });
});
