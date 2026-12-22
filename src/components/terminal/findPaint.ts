import type { CellSnapshot } from "@/lib/types";
import { cellSpan, ownerCol } from "./cellSpan";
import type { ViewportSegment } from "./findState";
import { TERM_THEME } from "./theme";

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

function rectFor(
  segment: ViewportSegment,
  metrics: { cellWidth: number; cellHeight: number },
  grid: CellSnapshot[][],
): FindRect {
  const cells = grid[segment.row] ?? [];
  const startCol = ownerCol(cells, segment.startCol);
  const endCol = segment.endCol + (cellSpan(cells, segment.endCol) - 1);
  return {
    x: startCol * metrics.cellWidth,
    y: segment.row * metrics.cellHeight,
    width: (endCol - startCol + 1) * metrics.cellWidth,
    height: metrics.cellHeight,
    current: segment.current,
  };
}

export function findRects(
  segments: ViewportSegment[],
  metrics: { cellWidth: number; cellHeight: number },
  grid: CellSnapshot[][],
): FindRect[] {
  return segments.map((segment) => rectFor(segment, metrics, grid));
}

export function paintFindMatches(entry: FindPaintTarget, ys: Iterable<number>): void {
  if (!entry.find) return;
  const rows = new Set(ys);
  const segments = entry.find.segments().filter((segment) => rows.has(segment.row));
  for (const rect of findRects(segments, entry.metrics, entry.grid)) {
    entry.ctx.fillStyle = rect.current
      ? TERM_THEME.findCurrentBackground
      : TERM_THEME.findMatchBackground;
    entry.ctx.fillRect(rect.x, rect.y, rect.width, rect.height);
  }
}
