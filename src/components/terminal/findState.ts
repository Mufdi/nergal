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

export function stepIndex(current: number, delta: 1 | -1, total: number): number {
  if (total <= 0) return 0;
  return (current + delta + total) % total;
}

export function counterText(state: {
  query: string;
  total: number;
  current: number;
  truncated: boolean;
}): string {
  if (state.query === "") return "";
  if (state.total === 0) return "No results";
  return `${state.current + 1} of ${state.total}${state.truncated ? "+" : ""}`;
}

export function viewportSegments(
  snapshot: FindSnapshot | null,
  viewportTop: number,
  rows: number,
  usable: boolean,
): ViewportSegment[] {
  if (!snapshot || !usable) return [];
  const out: ViewportSegment[] = [];
  snapshot.matches.forEach((match, index) => {
    for (const segment of match.segments) {
      const row = segment.stableRow - viewportTop;
      if (row < 0 || row >= rows) continue;
      out.push({
        row,
        startCol: segment.startCol,
        endCol: segment.endCol,
        current: index === snapshot.current,
      });
    }
  });
  return out;
}

export function snapshotUsable(
  snapshot: Pick<FindSnapshot, "epoch" | "altScreen">,
  view: { reflowEpoch: number; isAltScreen: boolean },
): boolean {
  return snapshot.epoch === view.reflowEpoch && snapshot.altScreen === view.isAltScreen;
}

export function pickCurrent(matches: SearchMatch[], viewportTop: number, rows: number): number {
  const lastVisible = viewportTop + rows - 1;
  let picked = -1;
  for (let i = 0; i < matches.length; i += 1) {
    const first = matches[i].segments[0];
    if (first && first.stableRow <= lastVisible) picked = i;
    else break;
  }
  return Math.max(picked, 0);
}

export type FindTargetKind = "quake" | "center";

export function findTarget(inputs: {
  zone: string;
  quakeEntryExists: boolean;
  centerEntryExists: boolean;
}): FindTargetKind | null {
  if (inputs.zone === "quake" && inputs.quakeEntryExists) return "quake";
  return inputs.centerEntryExists ? "center" : null;
}

export function shouldFocusTextarea(state: { ownsFocus: boolean; force: boolean }): boolean {
  return state.force || !state.ownsFocus;
}
