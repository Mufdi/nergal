import type { CellSnapshot } from "@/lib/types";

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

export function cellPlan(_cell: CellSnapshot, _geometry: CellGeometry, theme: { fg: string; bg: string }): CellPlan {
  return { drawGlyph: true, glyphColor: theme.fg, alpha: 1, underline: null, underlineColor: theme.fg, strike: null };
}

export function underlinePlan(_style: UnderlineKind, _geometry: CellGeometry): UnderlinePlan {
  return { kind: "segments", segments: [] };
}

export function strikePlan(_geometry: CellGeometry): Segment {
  return { x: 0, y: 0, w: 0, h: 0 };
}

export function cursorPlan(
  _shape: "block" | "underline" | "bar",
  _cell: CellSnapshot,
  _col: number,
  _row: number,
  _metrics: { cellWidth: number; cellHeight: number },
): CursorPlan {
  return { rect: { x: 0, y: 0, w: 0, h: 0 }, drawGlyph: true };
}
