import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { cellPlan, cursorPlan, underlinePlan, strikePlan, type CellGeometry, type UnderlinePlan } from "./textDecorations";

const THEME = { fg: "#ededef", bg: "#0a0a0b" };

function geometry(over: Partial<CellGeometry> = {}): CellGeometry {
  return { origin: 0, cellWidth: 8, cellHeight: 20, baseline: 15, thickness: 1, span: 1, ...over };
}

function cell(over: Partial<CellSnapshot> = {}): CellSnapshot {
  return { ch: "A", fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink: null, ...over };
}

function segments(plan: UnderlinePlan): { x: number; y: number; w: number; h: number }[] {
  if (plan.kind !== "segments") throw new Error("expected segments");
  return plan.segments;
}

function points(plan: UnderlinePlan): [number, number][] {
  if (plan.kind !== "polyline") throw new Error("expected polyline");
  return plan.points.map((p) => [p.x, p.y]);
}

describe("cellPlan colors and alpha", () => {
  it("dim is an alpha over the unchanged foreground color", () => {
    const plan = cellPlan(cell({ fg: [200, 100, 50, 255], dim: true }), geometry(), THEME);
    expect(plan).toMatchObject({ drawGlyph: true, glyphColor: "rgb(200, 100, 50)", alpha: 0.5 });
  });

  it("dim on the default foreground keeps the theme foreground string", () => {
    const plan = cellPlan(cell({ dim: true }), geometry(), THEME);
    expect(plan).toMatchObject({ drawGlyph: true, glyphColor: "#ededef", alpha: 0.5 });
  });

  it("reverse with default colors draws the glyph in the theme background", () => {
    const plan = cellPlan(cell({ reverse: true }), geometry(), THEME);
    expect(plan.glyphColor).toBe("#0a0a0b");
  });

  it("reverse with dim keeps the swapped glyph color and the half alpha", () => {
    const plan = cellPlan(cell({ reverse: true, dim: true, fg: [200, 100, 50, 255] }), geometry(), THEME);
    expect(plan).toMatchObject({ drawGlyph: true, glyphColor: "#0a0a0b", alpha: 0.5 });
  });

  it("dim also dims the strike and the underline through the one plan alpha", () => {
    const plan = cellPlan(cell({ dim: true, strike: true, underline: true }), geometry(), THEME);
    expect(plan.alpha).toBe(0.5);
    expect(plan.strike).not.toBeNull();
    expect(plan.underline).not.toBeNull();
  });

  it("underline color wins over the foreground for the underline only", () => {
    const plan = cellPlan(
      cell({ fg: [255, 0, 0, 255], underline: true, underline_color: [0, 255, 0, 255] }),
      geometry(),
      THEME,
    );
    expect(plan.glyphColor).toBe("rgb(255, 0, 0)");
    expect(plan.underlineColor).toBe("rgb(0, 255, 0)");
  });

  it("without an underline color the underline takes the glyph color", () => {
    const plan = cellPlan(cell({ fg: [255, 0, 0, 255], underline: true }), geometry(), THEME);
    expect(plan.underlineColor).toBe("rgb(255, 0, 0)");
  });
});

describe("cellPlan visibility and defaults", () => {
  it("a hidden cell plans no glyph, no underline and no strike", () => {
    const plan = cellPlan(
      cell({ ch: "X", bg: [0, 0, 255, 255], underline: true, strike: true, hidden: true }),
      geometry(),
      THEME,
    );
    expect(plan.drawGlyph).toBe(false);
    expect(plan.underline).toBeNull();
    expect(plan.strike).toBeNull();
  });

  it("a cell without the new fields reads as defaults and underlines single only when underline is true", () => {
    const plain = cellPlan(cell(), geometry(), THEME);
    expect(plain).toMatchObject({ drawGlyph: true, alpha: 1, underline: null, strike: null });

    const underlined = cellPlan(cell({ underline: true }), geometry(), THEME);
    expect(segments(underlined.underline!)).toEqual([{ x: 0, y: 16, w: 8, h: 1 }]);
  });
});

describe("underlinePlan geometry", () => {
  it("single, double and dotted and dashed segments at 8 x 20", () => {
    const g = geometry();
    expect(segments(underlinePlan("single", g))).toEqual([{ x: 0, y: 16, w: 8, h: 1 }]);
    expect(segments(underlinePlan("double", g))).toEqual([
      { x: 0, y: 16, w: 8, h: 1 },
      { x: 0, y: 18, w: 8, h: 1 },
    ]);
    expect(segments(underlinePlan("dotted", g))).toEqual([0, 2, 4, 6].map((x) => ({ x, y: 16, w: 1, h: 1 })));
    expect(segments(underlinePlan("dashed", g))).toEqual([
      { x: 0, y: 16, w: 3, h: 1 },
      { x: 4, y: 16, w: 3, h: 1 },
    ]);
  });

  it("curly is a five point wave whose first and last point share a y", () => {
    expect(points(underlinePlan("curly", geometry()))).toEqual([
      [0, 17],
      [2, 16],
      [4, 17],
      [6, 18],
      [8, 17],
    ]);
  });

  it("dotted and dashed phase comes from the absolute x across 9 px neighbors", () => {
    const first = geometry({ cellWidth: 9, origin: 0 });
    const second = geometry({ cellWidth: 9, origin: 9 });
    const xs = (plan: UnderlinePlan) => segments(plan).map((s) => s.x);
    const span = (plan: UnderlinePlan) => segments(plan).map((s) => [s.x, s.w]);

    expect(xs(underlinePlan("dotted", first))).toEqual([0, 2, 4, 6, 8]);
    expect(xs(underlinePlan("dotted", second))).toEqual([1, 3, 5, 7]);
    expect(span(underlinePlan("dashed", first))).toEqual([
      [0, 3],
      [4, 3],
      [8, 1],
    ]);
    expect(span(underlinePlan("dashed", second))).toEqual([
      [0, 2],
      [3, 3],
      [7, 2],
    ]);
  });

  it("double and curly stay inside a 15 px cell", () => {
    const small = geometry({ cellHeight: 15, baseline: 12 });
    expect(segments(underlinePlan("double", small)).map((s) => s.y)).toEqual([12, 14]);
    const ys = points(underlinePlan("curly", small)).map(([, y]) => y);
    expect(Math.min(...ys)).toBeGreaterThanOrEqual(12);
    expect(Math.max(...ys)).toBeLessThanOrEqual(14);
  });

  it("a wide cell draws one decoration across both columns with one curly period per column", () => {
    const wide = geometry({ span: 2 });
    expect(segments(underlinePlan("single", wide))).toEqual([{ x: 0, y: 16, w: 16, h: 1 }]);
    expect(points(underlinePlan("curly", wide))).toEqual([
      [0, 17],
      [2, 16],
      [4, 17],
      [6, 18],
      [8, 17],
      [10, 16],
      [12, 17],
      [14, 18],
      [16, 17],
    ]);
  });
});

describe("strikePlan", () => {
  it("is one segment through floor(cellHeight / 2)", () => {
    expect(strikePlan(geometry())).toEqual({ x: 0, y: 10, w: 8, h: 1 });
  });
});

describe("cursorPlan", () => {
  it("returns the rectangle of each shape at column 2, row 3 of an 8 x 20 cell", () => {
    const metrics = { cellWidth: 8, cellHeight: 20 };
    expect(cursorPlan("block", cell(), 2, 3, metrics).rect).toEqual({ x: 16, y: 60, w: 8, h: 20 });
    expect(cursorPlan("underline", cell(), 2, 3, metrics).rect).toEqual({ x: 16, y: 78, w: 8, h: 2 });
    expect(cursorPlan("bar", cell(), 2, 3, metrics).rect).toEqual({ x: 16, y: 60, w: 1, h: 20 });
  });

  it("a hidden cell under a block cursor shows no glyph while a normal cell does", () => {
    const metrics = { cellWidth: 8, cellHeight: 20 };
    const hidden = cursorPlan("block", cell({ ch: "X", hidden: true }), 0, 0, metrics);
    expect(hidden.rect).toEqual({ x: 0, y: 0, w: 8, h: 20 });
    expect(hidden.drawGlyph).toBe(false);
    expect(cursorPlan("block", cell({ ch: "X" }), 0, 0, metrics).drawGlyph).toBe(true);
  });
});
