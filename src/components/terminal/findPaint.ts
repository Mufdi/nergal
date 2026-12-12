import type { CellSnapshot } from "@/lib/types";
import type { ViewportSegment } from "./findState";

export interface FindRect {
  x: number;
  y: number;
  width: number;
  height: number;
  current: boolean;
}

export interface FindPaintTarget {
  ctx: { fillStyle: unknown; fillRect(x: number, y: number, w: number, h: number): void };
  metrics: { cellWidth: number; cellHeight: number };
  grid: CellSnapshot[][];
  find: { segments(): ViewportSegment[] } | null;
}

export function findRects(
  _segments: ViewportSegment[],
  _metrics: { cellWidth: number; cellHeight: number },
  _grid: CellSnapshot[][],
): FindRect[] {
  return [];
}

export function paintFindMatches(_entry: FindPaintTarget, _ys: Iterable<number>): void {}
