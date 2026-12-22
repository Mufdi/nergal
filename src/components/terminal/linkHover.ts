import type { CellSnapshot } from "@/lib/types";
import type { LinkKind, LinkSpan } from "./linkDetect";

export type CacheState = "hit" | "miss" | "unknown";

export type HoverEvent = "margin" | "mousedown" | "drag-start" | "mouseleave" | "blur" | "mousemove-cell";

export interface HoverAfter {
  hover: "keep" | "clear";
  clearPointer: boolean;
  forceCtrlFalse: boolean;
}

export function hyperlinkRun(cells: CellSnapshot[], col: number): { startCol: number; endCol: number } | null {
  const uri = cells[col]?.hyperlink;
  if (!uri) return null;
  let startCol = col;
  while (startCol > 0 && cells[startCol - 1].hyperlink === uri) startCol -= 1;
  let endCol = col;
  while (endCol < cells.length - 1 && cells[endCol + 1].hyperlink === uri) endCol += 1;
  return { startCol, endCol };
}

export function cellInSpans(spans: LinkSpan[] | null | undefined, row: number, col: number): boolean {
  if (!spans) return false;
  return spans.some((s) => s.row === row && col >= s.startCol && col <= s.endCol);
}

export function spansEqual(a: LinkSpan[] | null | undefined, b: LinkSpan[] | null | undefined): boolean {
  const left = a ?? [];
  const right = b ?? [];
  return (
    left.length === right.length &&
    left.every((s, i) => s.row === right[i].row && s.startCol === right[i].startCol && s.endCol === right[i].endCol)
  );
}

export function spanRows(spans: LinkSpan[] | null | undefined): number[] {
  if (!spans) return [];
  return [...new Set(spans.map((s) => s.row))].sort((a, b) => a - b);
}

export function hoverNeedsRefresh(args: {
  spans: LinkSpan[];
  chain: { first: number; last: number } | null;
  touchedRows: number[];
  scrollChanged: boolean;
  isDragging: boolean;
}): boolean {
  if (args.isDragging) return false;
  if (args.scrollChanged) return true;
  const { chain } = args;
  return args.touchedRows.some(
    (row) =>
      args.spans.some((s) => s.row === row) || (chain !== null && row >= chain.first && row <= chain.last),
  );
}

export function hoverAfter(event: HoverEvent): HoverAfter {
  switch (event) {
    case "mousemove-cell":
      return { hover: "keep", clearPointer: false, forceCtrlFalse: false };
    case "margin":
    case "mouseleave":
      return { hover: "clear", clearPointer: true, forceCtrlFalse: false };
    case "blur":
      return { hover: "clear", clearPointer: true, forceCtrlFalse: true };
    case "mousedown":
    case "drag-start":
      return { hover: "clear", clearPointer: false, forceCtrlFalse: false };
  }
}

export function resolveHover(args: {
  cell: { row: number; col: number };
  ctrl: boolean;
  osc8: LinkSpan[] | null;
  detected: { kind: LinkKind; spans: LinkSpan[] } | null;
  cacheState: CacheState;
}): LinkSpan[] {
  if (args.osc8 && args.osc8.length > 0) return args.osc8;
  const { detected } = args;
  if (!args.ctrl || !detected) return [];
  if (detected.kind === "path" && args.cacheState !== "hit") return [];
  return detected.spans;
}
