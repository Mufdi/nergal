import type { SearchMatch } from "@/lib/types";

export interface FindSnapshot {
  query: string;
  caseSensitive: boolean;
  matches: SearchMatch[];
  truncated: boolean;
  altScreen: boolean;
  epoch: number;
  current: number;
}

export interface ViewportSegment {
  row: number;
  startCol: number;
  endCol: number;
  current: boolean;
}

export function stepIndex(current: number, _delta: 1 | -1, _total: number): number {
  return current;
}

export function counterText(_state: {
  query: string;
  total: number;
  current: number;
  truncated: boolean;
}): string {
  return "";
}

export function viewportSegments(
  _snapshot: FindSnapshot | null,
  _viewportTop: number,
  _rows: number,
  _usable: boolean,
): ViewportSegment[] {
  return [];
}

export function snapshotUsable(
  _snapshot: Pick<FindSnapshot, "epoch" | "altScreen">,
  _view: { reflowEpoch: number; isAltScreen: boolean },
): boolean {
  return true;
}

export function pickCurrent(_matches: SearchMatch[], _viewportTop: number, _rows: number): number {
  return 0;
}

export type FindTargetKind = "quake" | "center";

export function findTarget(_inputs: {
  zone: string;
  quakeEntryExists: boolean;
  centerEntryExists: boolean;
}): FindTargetKind | null {
  return "center";
}

export function shouldFocusTextarea(_state: { ownsFocus: boolean; force: boolean }): boolean {
  return true;
}
