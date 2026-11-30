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

export function paintSelectionRows(_entry: SelectionPaintTarget, _rows: Iterable<number>): void {}

export function paintSelection(_entry: SelectionPaintTarget): void {}
