import { orderSelection, type Selection } from "./imageSelection";

export interface RepaintPainters {
  paintRow(y: number): void;
  paintOverlays(ys: number[]): void;
  paintCursor(): void;
}

export function repaintRows(ys: Iterable<number>, rows: number, cursorY: number, p: RepaintPainters): void {
  const inRange = [...new Set(ys)].filter((y) => y >= 0 && y < rows).sort((a, b) => a - b);
  if (inRange.length === 0) return;
  for (const y of inRange) p.paintRow(y);
  p.paintOverlays(inRange);
  if (inRange.includes(cursorY)) p.paintCursor();
}

export function selectionRowExtent(selection: Selection, delta: number, rows: number): number[] {
  const { startRow, endRow } = orderSelection(selection);
  const extent: number[] = [];
  for (let row = startRow; row <= endRow; row += 1) {
    const displayRow = row + delta;
    if (displayRow >= 0 && displayRow < rows) extent.push(displayRow);
  }
  return extent;
}
