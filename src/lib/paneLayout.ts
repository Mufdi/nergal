import type { FocusZone } from "./focusZoneSync";

export interface Pane {
  id: string;
  sessionId: string | null;
  shellId?: string;
  size: number;
}

export interface PaneLayout {
  panes: Pane[];
  focusedIndex: number;
  nextPaneId: number;
  lastSessionPaneId?: string;
}

export type PaneDir = 1 | -1;
export type OpenPaneResult = "focused" | "filled" | "opened" | "no-room";
export type PaneWalk = { kind: "pane"; index: number } | { kind: "zone" };
export type PaneTabMarker = "focused" | "other";

export interface CollapseKeys {
  panes: string;
  noSession: string;
}

export const MIN_PANE_COLS = 60;
export const PANE_FRAME_PX = 20;
export const PANE_HANDLE_PX = 8;

export function initialPaneLayout(): PaneLayout {
  return { panes: [{ id: "pane-0", sessionId: null, size: 100 }], focusedIndex: 0, nextPaneId: 1 };
}

function equalSizes(panes: Pane[]): Pane[] {
  const size = 100 / panes.length;
  return panes.map((p) => ({ ...p, size }));
}

export function focusedSessionId(layout: PaneLayout): string | null {
  return layout.panes[layout.focusedIndex]?.sessionId ?? null;
}

export function paneIndexOf(layout: PaneLayout, sessionId: string): number {
  return layout.panes.findIndex((p) => p.sessionId === sessionId);
}

export function focusPaneAt(layout: PaneLayout, index: number): PaneLayout {
  if (index < 0 || index >= layout.panes.length || index === layout.focusedIndex) return layout;
  return { ...layout, focusedIndex: index };
}

function setSessionAt(layout: PaneLayout, index: number, sessionId: string | null): PaneLayout {
  const panes = layout.panes.map((p, i) => (i === index ? { ...p, sessionId } : p));
  return { ...layout, panes };
}

/// Every session writer in the app goes through this rule, so with one pane
/// the atom behaves exactly like the plain atom it replaced.
export function activateSession(layout: PaneLayout, sessionId: string | null): PaneLayout {
  if (sessionId === null) {
    if (layout.panes.length !== 1 || layout.panes[0].sessionId === null) return layout;
    return setSessionAt(layout, 0, null);
  }
  const index = paneIndexOf(layout, sessionId);
  if (index >= 0) return focusPaneAt(layout, index);
  return setSessionAt(layout, layout.focusedIndex, sessionId);
}

export function openPaneBeside(
  layout: PaneLayout,
  sessionId: string,
  capacity: number,
): { layout: PaneLayout; result: OpenPaneResult } {
  const existing = paneIndexOf(layout, sessionId);
  if (existing >= 0) return { layout: focusPaneAt(layout, existing), result: "focused" };
  if (layout.panes.length === 1 && layout.panes[0].sessionId === null) {
    return { layout: setSessionAt(layout, 0, sessionId), result: "filled" };
  }
  if (layout.panes.length + 1 > capacity) return { layout, result: "no-room" };
  const at = layout.focusedIndex + 1;
  const panes = [...layout.panes];
  panes.splice(at, 0, { id: `pane-${layout.nextPaneId}`, sessionId, size: 0 });
  return {
    layout: { panes: equalSizes(panes), focusedIndex: at, nextPaneId: layout.nextPaneId + 1 },
    result: "opened",
  };
}

export function closePane(layout: PaneLayout, index: number): PaneLayout {
  if (layout.panes.length <= 1 || index < 0 || index >= layout.panes.length) return layout;
  const panes = layout.panes.filter((_, i) => i !== index);
  let focusedIndex = layout.focusedIndex;
  if (index === focusedIndex) focusedIndex = Math.max(0, index - 1);
  else if (index < focusedIndex) focusedIndex -= 1;
  return { ...layout, panes: equalSizes(panes), focusedIndex };
}

export function removeSessions(
  layout: PaneLayout,
  sessionIds: string[],
): { layout: PaneLayout; closedPane: boolean } {
  const ids = new Set(sessionIds);
  const survivors = layout.panes.filter((p) => p.sessionId === null || !ids.has(p.sessionId));
  if (survivors.length === layout.panes.length) return { layout, closedPane: false };

  if (layout.panes.length === 1) {
    return { layout: setSessionAt(layout, 0, null), closedPane: false };
  }
  if (survivors.length === 0) {
    return {
      layout: {
        panes: [{ id: `pane-${layout.nextPaneId}`, sessionId: null, size: 100 }],
        focusedIndex: 0,
        nextPaneId: layout.nextPaneId + 1,
      },
      closedPane: true,
    };
  }
  const focused = layout.panes[layout.focusedIndex];
  let focusedIndex = survivors.indexOf(focused);
  if (focusedIndex < 0) {
    let left = 0;
    for (let i = layout.focusedIndex - 1; i >= 0; i--) {
      const at = survivors.indexOf(layout.panes[i]);
      if (at >= 0) {
        left = at;
        break;
      }
    }
    focusedIndex = left;
  }
  return {
    layout: { ...layout, panes: equalSizes(survivors), focusedIndex },
    closedPane: true,
  };
}

export function reopenPaneAt(
  layout: PaneLayout,
  sessionId: string,
  index: number,
  focus: boolean,
): PaneLayout {
  const existing = paneIndexOf(layout, sessionId);
  if (existing >= 0) return focus ? focusPaneAt(layout, existing) : layout;
  if (layout.panes.length === 1 && layout.panes[0].sessionId === null) {
    return setSessionAt(layout, 0, sessionId);
  }
  const at = Math.max(0, Math.min(index, layout.panes.length));
  const panes = [...layout.panes];
  panes.splice(at, 0, { id: `pane-${layout.nextPaneId}`, sessionId, size: 0 });
  let focusedIndex = focus ? at : layout.focusedIndex;
  if (!focus && at <= layout.focusedIndex) focusedIndex += 1;
  return { panes: equalSizes(panes), focusedIndex, nextPaneId: layout.nextPaneId + 1 };
}

export function neighborPaneIndex(layout: PaneLayout, dir: PaneDir): number | null {
  const next = layout.focusedIndex + dir;
  return next >= 0 && next < layout.panes.length ? next : null;
}

export function paneWalk(layout: PaneLayout, zone: FocusZone, dir: PaneDir): PaneWalk {
  if (zone !== "terminal") return { kind: "zone" };
  const index = neighborPaneIndex(layout, dir);
  return index === null ? { kind: "zone" } : { kind: "pane", index };
}

function sessionsInPanes(layout: PaneLayout): Set<string> {
  const set = new Set<string>();
  for (const p of layout.panes) if (p.sessionId) set.add(p.sessionId);
  return set;
}

function tabAfterFocused(tabIds: string[], layout: PaneLayout, dir: PaneDir): string | null {
  if (tabIds.length === 0) return null;
  const occupied = sessionsInPanes(layout);
  const focused = focusedSessionId(layout);
  const from = focused ? tabIds.indexOf(focused) : -1;
  const n = tabIds.length;
  const start = from >= 0 ? from : dir === 1 ? -1 : 0;
  for (let step = 1; step <= n; step++) {
    const id = tabIds[(((start + dir * step) % n) + n) % n];
    if (!occupied.has(id)) return id;
  }
  return null;
}

export function cycleTabForFocusedPane(
  tabIds: string[],
  layout: PaneLayout,
  dir: PaneDir,
): string | null {
  return tabAfterFocused(tabIds, layout, dir);
}

export function nextTabForPane(tabIds: string[], layout: PaneLayout): string | null {
  return tabAfterFocused(tabIds, layout, 1);
}

export function setPaneSizes(layout: PaneLayout, sizes: Record<string, number>): PaneLayout {
  const keys = Object.keys(sizes);
  if (keys.length !== layout.panes.length || !layout.panes.every((p) => p.id in sizes)) {
    return layout;
  }
  if (layout.panes.every((p) => p.size === sizes[p.id])) return layout;
  return { ...layout, panes: layout.panes.map((p) => ({ ...p, size: sizes[p.id] })) };
}

export function paneMinWidthPx(cellCssWidth: number): number {
  return MIN_PANE_COLS * cellCssWidth + PANE_FRAME_PX;
}

export function maxPaneCount(rowWidthPx: number, minPanePx: number): number {
  const n = Math.floor((rowWidthPx + PANE_HANDLE_PX) / (minPanePx + PANE_HANDLE_PX));
  return Math.max(1, n);
}

export function clampedPaneMinPx(rowWidthPx: number, paneCount: number, minPanePx: number): number {
  const share = Math.floor((rowWidthPx - (paneCount - 1) * PANE_HANDLE_PX) / paneCount);
  return Math.min(minPanePx, share);
}

export function paneTabMarker(tabId: string, layout: PaneLayout): PaneTabMarker | null {
  if (layout.panes.length < 2) return null;
  const index = paneIndexOf(layout, tabId);
  if (index < 0) return null;
  return index === layout.focusedIndex ? "focused" : "other";
}

export function collapseCarry(
  prev: PaneLayout,
  next: PaneLayout,
  map: Record<string, boolean>,
  keys: CollapseKeys,
): Record<string, boolean> | null {
  const before = prev.panes.length;
  const after = next.panes.length;
  if (before < 2 && after >= 2) {
    return { [keys.panes]: map[focusedSessionId(prev) ?? keys.noSession] ?? true };
  }
  if (before >= 2 && after < 2) {
    return { [focusedSessionId(next) ?? keys.noSession]: map[keys.panes] ?? true };
  }
  return null;
}

export function paneCapacity(rowWidthPx: number, rightPanelPx: number, minPanePx: number): number {
  const room = rightPanelPx > 0 ? rowWidthPx + rightPanelPx + PANE_HANDLE_PX : rowWidthPx;
  return maxPaneCount(room, minPanePx);
}

export function isShellPane(_pane: Pane): boolean {
  return false;
}

export function sessionPaneCount(layout: PaneLayout): number {
  return layout.panes.length;
}

export function focusedPaneKey(layout: PaneLayout): string | null {
  return focusedSessionId(layout);
}

export function focusedShellId(_layout: PaneLayout): string | null {
  return null;
}

export function shellIdsOf(_layout: PaneLayout): string[] {
  return [];
}

export function removedShellIds(_prev: PaneLayout, _next: PaneLayout): string[] {
  return [];
}

export function openShellPaneBeside(
  layout: PaneLayout,
  _shellId: string,
  _capacity: number,
): { layout: PaneLayout; result: "opened" | "no-room" } {
  return { layout, result: "no-room" };
}

export function closeShellPane(layout: PaneLayout, _shellId: string): PaneLayout {
  return layout;
}
