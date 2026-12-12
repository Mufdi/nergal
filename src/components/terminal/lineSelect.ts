import type { CellSnapshot } from "@/lib/types";

export interface LogicalLine {
  first: number;
  last: number;
  text: string;
}

export interface TripleClickSelection {
  anchor: { row: number; col: number };
  head: { row: number; col: number };
  anchorRow: number;
  scrollOffset: number;
  text: string;
}

export function logicalLineSelection(
  _wrapped: boolean[],
  _grid: CellSnapshot[][],
  row: number,
  _cols: number,
): LogicalLine {
  return { first: row, last: row, text: "" };
}

export function tripleClickSelection(
  _grid: CellSnapshot[][],
  _wrapped: boolean[],
  row: number,
  _cols: number,
  scrollOffset: number,
): TripleClickSelection {
  return {
    anchor: { row, col: 0 },
    head: { row, col: 0 },
    anchorRow: row,
    scrollOffset,
    text: "",
  };
}
