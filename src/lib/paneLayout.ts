export interface Pane {
  id: string;
  sessionId: string | null;
  size: number;
}

export interface PaneLayout {
  panes: Pane[];
  focusedIndex: number;
  nextPaneId: number;
}

export type PaneDir = 1 | -1;
export type PaneZone = "sidebar" | "terminal" | "panel" | "quake";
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

export function focusedSessionId(_layout: PaneLayout): string | null {
  return null;
}

export function paneIndexOf(_layout: PaneLayout, _sessionId: string): number {
  return -1;
}

export function activateSession(layout: PaneLayout, _sessionId: string | null): PaneLayout {
  return layout;
}

export function openPaneBeside(
  layout: PaneLayout,
  _sessionId: string,
  _capacity: number,
): { layout: PaneLayout; result: OpenPaneResult } {
  return { layout, result: "focused" };
}

export function closePane(layout: PaneLayout, _index: number): PaneLayout {
  return layout;
}

export function removeSessions(
  layout: PaneLayout,
  _sessionIds: string[],
): { layout: PaneLayout; closedPane: boolean } {
  return { layout, closedPane: false };
}

export function reopenPaneAt(
  layout: PaneLayout,
  _sessionId: string,
  _index: number,
  _focus: boolean,
): PaneLayout {
  return layout;
}

export function focusPaneAt(layout: PaneLayout, _index: number): PaneLayout {
  return layout;
}

export function neighborPaneIndex(_layout: PaneLayout, _dir: PaneDir): number | null {
  return null;
}

export function paneWalk(_layout: PaneLayout, _zone: PaneZone, _dir: PaneDir): PaneWalk {
  return { kind: "zone" };
}

export function cycleTabForFocusedPane(
  _tabIds: string[],
  _layout: PaneLayout,
  _dir: PaneDir,
): string | null {
  return null;
}

export function setPaneSizes(layout: PaneLayout, _sizes: Record<string, number>): PaneLayout {
  return layout;
}

export function paneMinWidthPx(_cellCssWidth: number): number {
  return 0;
}

export function maxPaneCount(_rowWidthPx: number, _minPanePx: number): number {
  return 0;
}

export function clampedPaneMinPx(_rowWidthPx: number, _paneCount: number, _minPanePx: number): number {
  return 0;
}

export function nextTabForPane(_tabIds: string[], _layout: PaneLayout): string | null {
  return null;
}

export function paneTabMarker(_tabId: string, _layout: PaneLayout): PaneTabMarker | null {
  return null;
}

export function collapseCarry(
  _prev: PaneLayout,
  _next: PaneLayout,
  _map: Record<string, boolean>,
  _keys: CollapseKeys,
): Record<string, boolean> | null {
  return null;
}
