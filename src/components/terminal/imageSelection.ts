import { TERM_THEME } from "./theme";

export interface CellCoord {
  col: number;
  row: number;
}

export interface Selection {
  anchor: CellCoord;
  head: CellCoord;
}

export interface SelectionPaintTarget {
  ctx: Pick<CanvasRenderingContext2D, "fillStyle" | "fillRect">;
  metrics: { cellWidth: number; cellHeight: number };
  cols: number;
  rows: number;
  scrollOffset: number;
  selection: Selection | null;
  selectionVisible: boolean;
  selectionScrollOffset: number;
}

export function orderSelection(sel: Selection): {
  startRow: number;
  endRow: number;
  startCol: number;
  endCol: number;
} {
  const { anchor, head } = sel;
  if (anchor.row < head.row || (anchor.row === head.row && anchor.col <= head.col)) {
    return { startRow: anchor.row, endRow: head.row, startCol: anchor.col, endCol: head.col };
  }
  return { startRow: head.row, endRow: anchor.row, startCol: head.col, endCol: anchor.col };
}

// Tinting only the rows that were just repainted: the tint is translucent, so tinting an untouched row again darkens it every frame.
export function paintSelectionRows(entry: SelectionPaintTarget, rows: Iterable<number>): void {
  if (!entry.selection || !entry.selectionVisible) return;
  const { anchor, head } = entry.selection;
  if (anchor.col === head.col && anchor.row === head.row) return;

  const { startRow, endRow, startCol, endCol } = orderSelection(entry.selection);
  const { ctx, metrics, cols } = entry;
  const delta = entry.scrollOffset - entry.selectionScrollOffset;

  ctx.fillStyle = TERM_THEME.selectionBackground;
  for (const displayRow of rows) {
    const row = displayRow - delta;
    if (row < startRow || row > endRow) continue;
    const from = row === startRow ? startCol : 0;
    const to = row === endRow ? endCol : cols - 1;
    ctx.fillRect(from * metrics.cellWidth, displayRow * metrics.cellHeight, (to - from + 1) * metrics.cellWidth, metrics.cellHeight);
  }
}

export function paintSelection(entry: SelectionPaintTarget): void {
  if (!entry.selection) return;
  const { startRow, endRow } = orderSelection(entry.selection);
  const delta = entry.scrollOffset - entry.selectionScrollOffset;
  const visible: number[] = [];
  for (let row = startRow; row <= endRow; row += 1) {
    const displayRow = row + delta;
    if (displayRow >= 0 && displayRow < entry.rows) visible.push(displayRow);
  }
  paintSelectionRows(entry, visible);
}
