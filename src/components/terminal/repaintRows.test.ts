import { describe, expect, it } from "vitest";
import { repaintRows, selectionRowExtent } from "./repaintRows";

function recorder() {
  const calls: string[] = [];
  const overlays: number[][] = [];
  return {
    calls,
    overlays,
    painters: {
      paintRow: (y: number) => calls.push(`row:${y}`),
      paintOverlays: (ys: number[]) => {
        overlays.push(ys);
        calls.push("overlays");
      },
      paintCursor: () => calls.push("cursor"),
    },
  };
}

describe("repaintRows", () => {
  it("calls nothing when every row is out of range, as for a cursor at row 30 of 24", () => {
    const r = recorder();
    repaintRows([30], 24, 30, r.painters);
    expect(r.calls).toEqual([]);
  });

  it("calls nothing for an empty list", () => {
    const r = recorder();
    repaintRows([], 24, 0, r.painters);
    expect(r.calls).toEqual([]);
  });

  it("drops out-of-range rows, deduplicates and sorts, then paints overlays once after every row", () => {
    const r = recorder();
    repaintRows(new Set([5, 3, 30, -1, 1]), 24, 99, r.painters);
    expect(r.calls).toEqual(["row:1", "row:3", "row:5", "overlays"]);
    expect(r.overlays).toEqual([[1, 3, 5]]);
  });

  it("deduplicates repeats from a plain array", () => {
    const r = recorder();
    repaintRows([4, 2, 4, 2], 24, 99, r.painters);
    expect(r.overlays).toEqual([[2, 4]]);
  });

  it("paints the cursor last, and only when its row is among the repainted rows", () => {
    const withCursor = recorder();
    repaintRows([2, 7], 24, 7, withCursor.painters);
    expect(withCursor.calls).toEqual(["row:2", "row:7", "overlays", "cursor"]);

    const without = recorder();
    repaintRows([2, 7], 24, 3, without.painters);
    expect(without.calls).toEqual(["row:2", "row:7", "overlays"]);
  });
});

describe("selectionRowExtent", () => {
  const selection = { anchor: { col: 2, row: 3 }, head: { col: 5, row: 6 } };

  it("covers the old and the new rows of a selection shifted by a scroll delta of 2", () => {
    const old = selectionRowExtent(selection, 0, 24);
    const shifted = selectionRowExtent(selection, 2, 24);
    expect(old).toEqual([3, 4, 5, 6]);
    expect(shifted).toEqual([5, 6, 7, 8]);
    expect([...new Set([...old, ...shifted])].sort((a, b) => a - b)).toEqual([3, 4, 5, 6, 7, 8]);
  });

  it("drops rows that the shift moves off the screen", () => {
    const low = { anchor: { col: 0, row: 20 }, head: { col: 3, row: 23 } };
    expect(selectionRowExtent(low, 2, 24)).toEqual([22, 23]);
    expect(selectionRowExtent(low, -21, 24)).toEqual([0, 1, 2]);
  });
});
