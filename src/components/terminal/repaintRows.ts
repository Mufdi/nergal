import type { Selection } from "./imageSelection";

export interface RepaintPainters {
  paintRow(y: number): void;
  paintOverlays(ys: number[]): void;
  paintCursor(): void;
}

export function repaintRows(_ys: Iterable<number>, _rows: number, _cursorY: number, _p: RepaintPainters): void {}

export function selectionRowExtent(_selection: Selection, _delta: number, _rows: number): number[] {
  return [];
}
