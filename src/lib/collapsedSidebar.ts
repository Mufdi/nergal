export interface CollapsedSession {
  id: string;
  name: string;
  status: "idle" | "running" | "needs_attention" | "completed";
}

export interface CollapsedWorkspace {
  id: string;
  name: string;
  sessions: CollapsedSession[];
}

export type CollapsedEntry<W extends CollapsedWorkspace = CollapsedWorkspace> =
  | { kind: "session"; session: W["sessions"][number]; workspace: W }
  | { kind: "separator"; workspaceId: string; workspaceName: string };

export type SessionOpenOutcome = "transcript" | "open" | "open-resume";

export function buildCollapsedLayout<W extends CollapsedWorkspace>(workspaces: W[]): CollapsedEntry<W>[] {
  const entries: CollapsedEntry<W>[] = [];
  for (const workspace of workspaces) {
    const live = workspace.sessions.filter((s) => s.status !== "completed");
    if (live.length === 0) continue;
    if (entries.length > 0) {
      entries.push({ kind: "separator", workspaceId: workspace.id, workspaceName: workspace.name });
    }
    for (const session of live) entries.push({ kind: "session", session, workspace });
  }
  return entries;
}

export function currentIndex(selected: boolean[]): number {
  return selected.indexOf(true);
}

export function moveCursor(idx: number, count: number, key: "ArrowDown" | "ArrowUp"): number {
  if (count === 0) return -1;
  if (idx < 0) return key === "ArrowDown" ? 0 : count - 1;
  return key === "ArrowDown" ? Math.min(idx + 1, count - 1) : Math.max(idx - 1, 0);
}

export function resolveSessionOpen(state: {
  status: CollapsedSession["status"];
  fresh: boolean;
  hasTerminal: boolean;
}): SessionOpenOutcome {
  if (state.status === "completed") return "transcript";
  return !state.fresh && !state.hasTerminal ? "open-resume" : "open";
}
