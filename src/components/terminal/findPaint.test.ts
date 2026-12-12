import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { findRects, paintFindMatches } from "./findPaint";
import type { ViewportSegment } from "./findState";

const METRICS = { cellWidth: 8, cellHeight: 16 };

function cell(ch: string): CellSnapshot {
  return {
    ch,
    fg: null,
    bg: null,
    bold: false,
    italic: false,
    underline: false,
    reverse: false,
    hyperlink: null,
  };
}

const narrowRow = () => Array.from({ length: 12 }, () => cell("x"));
const grid = () => Array.from({ length: 5 }, narrowRow);

function seg(row: number, startCol: number, endCol: number, current = false): ViewportSegment {
  return { row, startCol, endCol, current };
}

describe("findRects", () => {
  it("converts a segment to pixels", () => {
    expect(findRects([seg(3, 4, 6)], METRICS, grid())).toMatchObject([
      { x: 32, y: 48, width: 24, height: 16 },
    ]);
  });

  it("widens a segment that ends on a double-width cell", () => {
    const rows = grid();
    rows[0] = [cell("a"), cell("b"), cell("c"), cell("d"), cell("中"), cell(""), ...narrowRow()];

    expect(findRects([seg(0, 4, 4)], METRICS, rows)).toMatchObject([{ x: 32, width: 16 }]);
  });
});

describe("paintFindMatches", () => {
  it("fills only the rows it is asked to repaint", () => {
    const fills: { x: number; y: number; w: number; h: number; style: unknown }[] = [];
    const ctx = {
      fillStyle: "" as unknown,
      fillRect(x: number, y: number, w: number, h: number) {
        fills.push({ x, y, w, h, style: this.fillStyle });
      },
    };
    const entry = {
      ctx,
      metrics: METRICS,
      grid: grid(),
      find: { segments: () => [seg(1, 0, 1), seg(2, 2, 3), seg(2, 6, 7, true), seg(3, 0, 0)] },
    };

    paintFindMatches(entry, [2]);

    expect(fills.map((f) => [f.x, f.y, f.w, f.h])).toEqual([
      [16, 32, 16, 16],
      [48, 32, 16, 16],
    ]);
    expect(fills[0].style).not.toBe(fills[1].style);
  });
});
