import type { CellSnapshot } from "@/lib/types";

export type LinkKind = "url" | "fileuri" | "path";

export interface LinkSpan {
  row: number;
  startCol: number;
  endCol: number;
}

export interface DetectedLink {
  start: number;
  end: number;
  kind: LinkKind;
  text: string;
}

export interface LinkMatch {
  kind: LinkKind;
  text: string;
  spans: LinkSpan[];
}

export interface PathSuffix {
  name: string;
  line: number | null;
  col: number | null;
}

export function rowChain(_wrapped: boolean[], row: number, _rows: number): { first: number; last: number } {
  return { first: row, last: row };
}

export function chainText(
  _grid: CellSnapshot[][],
  _first: number,
  _last: number,
): { text: string; map: { row: number; col: number }[] } {
  return { text: "", map: [] };
}

export function detectLinks(_text: string): DetectedLink[] {
  return [];
}

export function linkAtCell(
  _grid: CellSnapshot[][],
  _wrapped: boolean[],
  _row: number,
  _col: number,
): LinkMatch | null {
  return null;
}

export function splitPathSuffix(token: string): PathSuffix {
  return { name: token, line: null, col: null };
}
