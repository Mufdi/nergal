import type { CellSnapshot } from "@/lib/types";
import { chainText, rowChain } from "./linkDetect";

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
  wrapped: boolean[],
  grid: CellSnapshot[][],
  row: number,
  _cols: number,
): LogicalLine {
  const { first, last } = rowChain(wrapped, row, grid.length);
  const head = last > first ? chainText(grid, first, last - 1).text : "";
  return { first, last, text: head + chainText(grid, last, last).text.trimEnd() };
}

export function tripleClickSelection(
  grid: CellSnapshot[][],
  wrapped: boolean[],
  row: number,
  cols: number,
  scrollOffset: number,
): TripleClickSelection {
  const { first, last, text } = logicalLineSelection(wrapped, grid, row, cols);
  return {
    anchor: { row: first, col: 0 },
    head: { row: last, col: cols - 1 },
    anchorRow: first,
    scrollOffset,
    text,
  };
}
