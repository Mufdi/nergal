import { describe, expect, it } from "vitest";
import { TERM_THEME } from "./theme";
import { paintSelection, paintSelectionRows, type SelectionPaintTarget } from "./imageSelection";

const CELL_W = 10;
const CELL_H = 20;

function target() {
  const fills: { style: unknown; x: number; y: number; w: number; h: number }[] = [];
  const ctx = {
    fillStyle: "" as unknown,
    fillRect(x: number, y: number, w: number, h: number) {
      fills.push({ style: this.fillStyle, x, y, w, h });
    },
  };
  const entry: SelectionPaintTarget = {
    ctx: ctx as unknown as SelectionPaintTarget["ctx"],
    metrics: { cellWidth: CELL_W, cellHeight: CELL_H },
    cols: 80,
    rows: 24,
    scrollOffset: 0,
    selection: { anchor: { col: 3, row: 2 }, head: { col: 5, row: 10 } },
    selectionVisible: true,
    selectionScrollOffset: 0,
  };
  const rowsFilled = () => [...new Set(fills.map((f) => f.y / CELL_H))].sort((a, b) => a - b);
  return { entry, fills, rowsFilled };
}

describe("imageSelection", () => {
  it("paintSelection tints rows 2 to 10 with the selection span of each row", () => {
    const t = target();

    paintSelection(t.entry);

    expect(t.fills.map((f) => [f.y / CELL_H, f.x, f.w])).toEqual([
      [2, 30, 770],
      [3, 0, 800],
      [4, 0, 800],
      [5, 0, 800],
      [6, 0, 800],
      [7, 0, 800],
      [8, 0, 800],
      [9, 0, 800],
      [10, 0, 60],
    ]);
    expect(t.fills.every((f) => f.style === TERM_THEME.selectionBackground)).toBe(true);
  });

  it("100 repaints of the GIF rows never tint a selected row outside the GIF", () => {
    const t = target();

    for (let i = 0; i < 100; i += 1) paintSelectionRows(t.entry, [4, 5, 6, 7]);

    expect(t.rowsFilled()).toEqual([4, 5, 6, 7]);
    expect(t.fills).toHaveLength(400);
  });

  it("a requested row keeps its partial span at the selection edges and skips unselected rows", () => {
    const t = target();

    paintSelectionRows(t.entry, [0, 2, 10, 20]);

    expect(t.fills.map((f) => [f.y / CELL_H, f.x, f.w])).toEqual([
      [2, 30, 770],
      [10, 0, 60],
    ]);
  });
});
