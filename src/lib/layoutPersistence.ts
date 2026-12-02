import { isShellPane, lastSessionPaneIndex, type Pane, type PaneLayout } from "./paneLayout";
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

export function serializeLayout(layout: PaneLayout, tabs: string[]): SavedLayout {
  const panes: string[] = [];
  let focused = 0;
  const focusedAt = lastSessionPaneIndex(layout);
  layout.panes.forEach((pane, i) => {
    if (isShellPane(pane) || pane.sessionId === null) return;
    if (i === focusedAt) focused = panes.length;
    panes.push(pane.sessionId);
  });
  return { version: 1, panes, focused_index: focused, tabs };
}

function liveSessionIds(workspaces: Workspace[]): Set<string> {
  const live = new Set<string>();
  for (const ws of workspaces) {
    for (const s of ws.sessions) {
      if (s.status !== "completed" && !s.worktree_pending_delete) live.add(s.id);
    }
  }
  return live;
}

function keepFirstLive(ids: string[], live: Set<string>): string[] {
  const seen = new Set<string>();
  const kept: string[] = [];
  for (const id of ids) {
    if (!live.has(id) || seen.has(id)) continue;
    seen.add(id);
    kept.push(id);
  }
  return kept;
}

export function planRestore(saved: SavedLayout | null, workspaces: Workspace[]): RestorePlan {
  if (!saved) return { tabs: [], panes: [], focusedIndex: 0, launchOrder: [] };
  const live = liveSessionIds(workspaces);
  const panes = keepFirstLive(saved.panes, live);
  const tabs = keepFirstLive([...saved.tabs, ...panes], live);

  let focusedIndex = 0;
  for (let i = saved.focused_index; i >= 0; i--) {
    const at = i < saved.panes.length ? panes.indexOf(saved.panes[i]) : -1;
    if (at >= 0) {
      focusedIndex = at;
      break;
    }
  }

  const launchOrder = panes.length > 0 ? [panes[focusedIndex], ...panes.filter((_, i) => i !== focusedIndex)] : [];
  return { tabs, panes, focusedIndex, launchOrder };
}

export function restoredLayout(plan: RestorePlan, nextPaneId: number, shellPanes: Pane[] = []): PaneLayout {
  const size = 100 / (plan.panes.length + shellPanes.length);
  const sessionPanes = plan.panes.map((sessionId, i) => ({ id: `pane-${nextPaneId + i}`, sessionId, size }));
  const layout: PaneLayout = {
    panes: [...sessionPanes, ...shellPanes.map((p) => ({ ...p, size }))],
    focusedIndex: plan.focusedIndex,
    nextPaneId: nextPaneId + plan.panes.length,
  };
  if (shellPanes.length > 0) layout.lastSessionPaneId = sessionPanes[plan.focusedIndex]?.id;
  return layout;
}

export function isStartState(layout: PaneLayout, tabs: string[]): boolean {
  const sessionPanes = layout.panes.filter((p) => !isShellPane(p));
  return sessionPanes.length === 1 && sessionPanes[0].sessionId === null && tabs.length === 0;
}
