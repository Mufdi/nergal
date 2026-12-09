import type { CellSnapshot } from "@/lib/types";
import type { LinkKind, LinkSpan } from "./linkDetect";

export type CacheState = "hit" | "miss" | "unknown";

export type HoverEvent = "margin" | "mousedown" | "drag-start" | "mouseleave" | "blur" | "mousemove-cell";

export interface HoverAfter {
  hover: "keep" | "clear";
  clearPointer: boolean;
  forceCtrlFalse: boolean;
}

export function hyperlinkRun(_cells: CellSnapshot[], _col: number): { startCol: number; endCol: number } | null {
  return null;
}

export function cellInSpans(_spans: LinkSpan[] | null | undefined, _row: number, _col: number): boolean {
  return false;
}

export function spanRows(_spans: LinkSpan[] | null | undefined): number[] {
  return [];
}

export function hoverNeedsRefresh(_args: {
  spans: LinkSpan[];
  chain: { first: number; last: number } | null;
  touchedRows: number[];
  scrollChanged: boolean;
  isDragging: boolean;
}): boolean {
  return false;
}

export function hoverAfter(_event: HoverEvent): HoverAfter {
  return { hover: "keep", clearPointer: false, forceCtrlFalse: false };
}

export function resolveHover(_args: {
  cell: { row: number; col: number };
  ctrl: boolean;
  osc8: LinkSpan[] | null;
  detected: { kind: LinkKind; spans: LinkSpan[] } | null;
  cacheState: CacheState;
}): LinkSpan[] {
  return [];
}
