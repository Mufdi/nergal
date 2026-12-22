import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { cursorPlan } from "./textDecorations";

const CELL: CellSnapshot = { ch: "A", fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink: null };

describe("cursorPlan thickness follows the cell size", () => {
  it.each([
    { cellWidth: 18, cellHeight: 40, underline: 5, bar: 3 },
    { cellWidth: 8, cellHeight: 20, underline: 2, bar: 1 },
    { cellWidth: 4, cellHeight: 6, underline: 1, bar: 1 },
  ])("$cellWidth x $cellHeight", ({ cellWidth, cellHeight, underline, bar }) => {
    const metrics = { cellWidth, cellHeight };
    expect(cursorPlan("underline", CELL, 1, 1, metrics).rect).toEqual({
      x: cellWidth,
      y: cellHeight * 2 - underline,
      w: cellWidth,
      h: underline,
    });
    expect(cursorPlan("bar", CELL, 1, 1, metrics).rect).toEqual({ x: cellWidth, y: cellHeight, w: bar, h: cellHeight });
  });
});
