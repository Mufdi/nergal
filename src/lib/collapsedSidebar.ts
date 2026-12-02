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

export function buildCollapsedLayout<W extends CollapsedWorkspace>(_workspaces: W[]): CollapsedEntry<W>[] {
  return [];
}

export function currentIndex(_selected: boolean[]): number {
  return -2;
}

export function moveCursor(_idx: number, _count: number, _key: "ArrowDown" | "ArrowUp"): number {
  return -2;
}

export function resolveSessionOpen(_state: {
  status: CollapsedSession["status"];
  fresh: boolean;
  hasTerminal: boolean;
}): SessionOpenOutcome {
  return "open";
}
