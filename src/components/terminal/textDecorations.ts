import type { CellSnapshot } from "@/lib/types";
import { rgbaToCss } from "./theme";

export type UnderlineKind = "single" | "double" | "curly" | "dotted" | "dashed";

export interface Segment {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Point {
  x: number;
  y: number;
}

export type UnderlinePlan = { kind: "segments"; segments: Segment[] } | { kind: "polyline"; points: Point[] };

export interface CellGeometry {
  origin: number;
  cellWidth: number;
  cellHeight: number;
  baseline: number;
  thickness: number;
  span: 1 | 2;
}

export interface CellPlan {
  drawGlyph: boolean;
  glyphColor: string;
  alpha: 1 | 0.5;
  underline: UnderlinePlan | null;
  underlineColor: string;
  strike: Segment | null;
}

export interface CursorPlan {
  rect: Segment;
  drawGlyph: boolean;
}

export function cellPlan(cell: CellSnapshot, geometry: CellGeometry, theme: { fg: string; bg: string }): CellPlan {
  const glyphColor = cell.reverse ? rgbaToCss(cell.bg, theme.bg) : rgbaToCss(cell.fg, theme.fg);
  const alpha = cell.dim ? 0.5 : 1;
  if (cell.hidden) {
    return { drawGlyph: false, glyphColor, alpha, underline: null, underlineColor: glyphColor, strike: null };
  }
  const kind: UnderlineKind | null = cell.underline_style ?? (cell.underline ? "single" : null);
  return {
    drawGlyph: true,
    glyphColor,
    alpha,
    underline: kind ? underlinePlan(kind, geometry) : null,
    underlineColor: cell.underline_color ? rgbaToCss(cell.underline_color, glyphColor) : glyphColor,
    strike: cell.strike ? strikePlan(geometry) : null,
  };
}

function amplitudeFor(cellHeight: number): number {
  return cellHeight < 24 ? 1 : 2;
}

function blockStart(geometry: CellGeometry, blockHeight: number): number {
  return Math.min(geometry.baseline + 1, geometry.cellHeight - blockHeight);
}

function patternSegments(geometry: CellGeometry, y: number, dash: number, period: number): Segment[] {
  const width = geometry.cellWidth * geometry.span;
  const h = geometry.thickness;
  const segments: Segment[] = [];
  const first = Math.floor(geometry.origin / period) * period;
  for (let start = first; start < geometry.origin + width; start += period) {
    const from = Math.max(start, geometry.origin);
    const to = Math.min(start + dash, geometry.origin + width);
    if (to > from) segments.push({ x: from - geometry.origin, y, w: to - from, h });
  }
  return segments;
}

export function underlinePlan(style: UnderlineKind, geometry: CellGeometry): UnderlinePlan {
  const { thickness: t, cellWidth, span } = geometry;
  const width = cellWidth * span;
  switch (style) {
    case "single": {
      const y = blockStart(geometry, t);
      return { kind: "segments", segments: [{ x: 0, y, w: width, h: t }] };
    }
    case "double": {
      const y = blockStart(geometry, 3 * t);
      return {
        kind: "segments",
        segments: [
          { x: 0, y, w: width, h: t },
          { x: 0, y: y + 2 * t, w: width, h: t },
        ],
      };
    }
    case "dotted":
      return { kind: "segments", segments: patternSegments(geometry, blockStart(geometry, t), t, 2 * t) };
    case "dashed":
      return { kind: "segments", segments: patternSegments(geometry, blockStart(geometry, t), 3 * t, 4 * t) };
    case "curly": {
      const amplitude = amplitudeFor(geometry.cellHeight);
      const center = blockStart(geometry, 2 * amplitude + t) + amplitude;
      const offsets = [0, -amplitude, 0, amplitude];
      const step = cellWidth / 4;
      const points: Point[] = [];
      for (let column = 0; column < span; column += 1) {
        for (let i = 0; i < 4; i += 1) {
          points.push({ x: column * cellWidth + i * step, y: center + offsets[i] });
        }
      }
      points.push({ x: width, y: center });
      return { kind: "polyline", points };
    }
  }
}

export function strikePlan(geometry: CellGeometry): Segment {
  return {
    x: 0,
    y: Math.floor(geometry.cellHeight / 2),
    w: geometry.cellWidth * geometry.span,
    h: geometry.thickness,
  };
}

export function cursorPlan(
  shape: "block" | "underline" | "bar",
  cell: CellSnapshot,
  col: number,
  row: number,
  metrics: { cellWidth: number; cellHeight: number },
): CursorPlan {
  const x = col * metrics.cellWidth;
  const y = row * metrics.cellHeight;
  switch (shape) {
    case "underline": {
      const h = Math.max(1, Math.floor(metrics.cellHeight / 8));
      return { rect: { x, y: y + metrics.cellHeight - h, w: metrics.cellWidth, h }, drawGlyph: false };
    }
    case "bar":
      return { rect: { x, y, w: Math.max(1, Math.floor(metrics.cellWidth / 6)), h: metrics.cellHeight }, drawGlyph: false };
    case "block":
      return { rect: { x, y, w: metrics.cellWidth, h: metrics.cellHeight }, drawGlyph: !cell.hidden };
  }
}
