import type { PaneLayout } from "./paneLayout";
import type { Workspace } from "@/stores/workspace";

export interface SavedLayout {
  version: 1;
  panes: string[];
  focused_index: number;
  tabs: string[];
}

export interface RestorePlan {
  tabs: string[];
  panes: string[];
  focusedIndex: number;
  launchOrder: string[];
}

export function serializeLayout(_layout: PaneLayout, _tabs: string[]): SavedLayout {
  return { version: 1, panes: [], focused_index: 0, tabs: [] };
}

export function planRestore(_saved: SavedLayout | null, _workspaces: Workspace[]): RestorePlan {
  return { tabs: [], panes: [], focusedIndex: 0, launchOrder: [] };
}

export function restoredLayout(_plan: RestorePlan, nextPaneId: number): PaneLayout {
  return { panes: [], focusedIndex: 0, nextPaneId };
}

export function isStartState(_layout: PaneLayout, _tabs: string[]): boolean {
  return false;
}
