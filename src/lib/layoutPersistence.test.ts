import { describe, expect, it } from "vitest";
import { initialPaneLayout, type PaneLayout } from "./paneLayout";
import {
  isStartState,
  planRestore,
  restoredLayout,
  serializeLayout,
  type SavedLayout,
} from "./layoutPersistence";
import type { Session, Workspace } from "@/stores/workspace";

function session(id: string, over: Partial<Session> = {}): Session {
  return {
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
    ...over,
  };
}

function workspaces(...sessions: Session[]): Workspace[] {
  return [{ id: "w1", name: "w", repo_path: "/repo", sessions, created_at: 1, is_git: true }];
}

function saved(panes: string[], focused: number, tabs: string[]): SavedLayout {
  return { version: 1, panes, focused_index: focused, tabs };
}

function paneLayout(ids: (string | null)[], focusedIndex: number, sizes?: number[]): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: sizes?.[i] ?? 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

describe("serializeLayout", () => {
  it("serializes two panes and three tabs without sizes", () => {
    const out = serializeLayout(paneLayout(["s1", "s2"], 1, [60, 40]), ["s1", "s2", "s3"]);
    expect(out).toEqual({ version: 1, panes: ["s1", "s2"], focused_index: 1, tabs: ["s1", "s2", "s3"] });
  });

  it("serializes a single empty pane", () => {
    expect(serializeLayout(paneLayout([null], 0), ["s4"])).toEqual({
      version: 1,
      panes: [],
      focused_index: 0,
      tabs: ["s4"],
    });
  });

  it("maps the focus to the index among panes that hold a session", () => {
    expect(serializeLayout(paneLayout(["s1", null, "s2"], 2), []).focused_index).toBe(1);
    expect(serializeLayout(paneLayout(["s1", null, "s2"], 1), []).focused_index).toBe(0);
  });
});

describe("planRestore", () => {
  const all = workspaces(session("s1"), session("s2"), session("s3"));

  it("restores a full layout", () => {
    const plan = planRestore(saved(["s1", "s2"], 1, ["s1", "s2", "s3"]), all);
    expect(plan.panes).toEqual(["s1", "s2"]);
    expect(plan.focusedIndex).toBe(1);
    expect(plan.tabs).toEqual(["s1", "s2", "s3"]);
  });

  it("skips a deleted pane session and keeps the focus on the pane before it", () => {
    const plan = planRestore(saved(["s1", "s2", "s3"], 2, ["s1", "s2", "s3"]), workspaces(session("s1"), session("s2")));
    expect(plan.panes).toEqual(["s1", "s2"]);
    expect(plan.focusedIndex).toBe(1);
  });

  it("moves the focus to the nearest kept pane on the left", () => {
    const plan = planRestore(saved(["s1", "s2", "s3"], 1, []), workspaces(session("s1"), session("s3")));
    expect(plan.panes).toEqual(["s1", "s3"]);
    expect(plan.focusedIndex).toBe(0);
  });

  it("falls back to the first pane when nothing is on the left", () => {
    const plan = planRestore(saved(["s1", "s2", "s3"], 0, []), workspaces(session("s2"), session("s3")));
    expect(plan.panes).toEqual(["s2", "s3"]);
    expect(plan.focusedIndex).toBe(0);
  });

  it("skips completed and pending-delete sessions in the tabs", () => {
    const plan = planRestore(
      saved([], 0, ["s1", "s2", "s3"]),
      workspaces(session("s1"), session("s2", { status: "completed" }), session("s3", { worktree_pending_delete: true })),
    );
    expect(plan.tabs).toEqual(["s1"]);
  });

  it("skips completed and pending-delete sessions in the panes", () => {
    const plan = planRestore(
      saved(["s1", "s2", "s3"], 0, ["s1", "s2", "s3"]),
      workspaces(session("s1"), session("s2", { status: "completed" }), session("s3", { worktree_pending_delete: true })),
    );
    expect(plan.panes).toEqual(["s1"]);
  });

  it("has nothing left when every saved session is gone", () => {
    const plan = planRestore(saved(["s1"], 0, ["s1"]), workspaces());
    expect(plan.panes).toEqual([]);
    expect(plan.tabs).toEqual([]);
    expect(plan.launchOrder).toEqual([]);
  });

  it("restores a duplicate session once", () => {
    const plan = planRestore(saved(["s1", "s2", "s1"], 0, ["s1", "s2", "s1"]), all);
    expect(plan.panes).toEqual(["s1", "s2"]);
    expect(plan.tabs).toEqual(["s1", "s2"]);
  });

  it("appends a kept pane session that is missing from the saved tabs", () => {
    const plan = planRestore(saved(["s1", "s2"], 0, ["s1"]), all);
    expect(plan.tabs).toEqual(["s1", "s2"]);
  });

  it("gives no tabs and no panes for a missing layout", () => {
    const plan = planRestore(null, all);
    expect(plan.tabs).toEqual([]);
    expect(plan.panes).toEqual([]);
    expect(plan.launchOrder).toEqual([]);
  });

  it("starts the focused pane first, then the others left to right", () => {
    const plan = planRestore(saved(["s1", "s2", "s3"], 1, []), all);
    expect(plan.launchOrder).toEqual(["s2", "s1", "s3"]);
  });
});

describe("restoredLayout", () => {
  it("continues the pane ids from nextPaneId and takes the focus from the plan", () => {
    const layout = restoredLayout({ tabs: [], panes: ["s1", "s2"], focusedIndex: 1, launchOrder: ["s2", "s1"] }, 4);
    expect(layout.panes.map((p) => p.id)).toEqual(["pane-4", "pane-5"]);
    expect(layout.panes.map((p) => p.sessionId)).toEqual(["s1", "s2"]);
    expect(layout.focusedIndex).toBe(1);
    expect(layout.nextPaneId).toBe(6);
  });

  it("restores three panes at equal widths", () => {
    const layout = restoredLayout(
      { tabs: [], panes: ["s1", "s2", "s3"], focusedIndex: 0, launchOrder: ["s1", "s2", "s3"] },
      1,
    );
    expect(layout.panes.map((p) => p.size)).toEqual([100 / 3, 100 / 3, 100 / 3]);
  });
});

describe("isStartState", () => {
  it("is true for one empty pane and no tabs", () => {
    expect(isStartState(initialPaneLayout(), [])).toBe(true);
  });

  it("is false once a pane holds a session", () => {
    expect(isStartState(paneLayout(["s1"], 0), [])).toBe(false);
  });

  it("is false when a tab is open", () => {
    expect(isStartState(initialPaneLayout(), ["s1"])).toBe(false);
  });

  it("is false with two panes", () => {
    expect(isStartState(paneLayout([null, null], 0), [])).toBe(false);
  });
});

function withShell(
  specs: (string | null)[],
  focusedIndex: number,
  lastSessionPaneId?: string,
): PaneLayout {
  const out: PaneLayout = {
    panes: specs.map((spec, i) =>
      spec !== null && spec.startsWith("shell:")
        ? { id: `pane-${i}`, sessionId: null, shellId: spec.slice(6), size: 100 / specs.length }
        : { id: `pane-${i}`, sessionId: spec, size: 100 / specs.length },
    ),
    focusedIndex,
    nextPaneId: specs.length,
  };
  if (lastSessionPaneId) out.lastSessionPaneId = lastSessionPaneId;
  return out;
}

describe("shell panes in the saved layout", () => {
  it("never saves the shell pane", () => {
    expect(serializeLayout(withShell(["s1", "shell:x1"], 0), ["s1"])).toEqual({
      version: 1,
      panes: ["s1"],
      focused_index: 0,
      tabs: ["s1"],
    });
  });

  it("maps a focused shell pane to the last session pane", () => {
    expect(serializeLayout(withShell(["s1", "s2", "shell:x1"], 2, "pane-1"), []).focused_index).toBe(1);
    expect(serializeLayout(withShell(["s1", "shell:x1", "s2"], 1, "pane-2"), []).focused_index).toBe(1);
  });

  it("is a start state for an empty session pane and a shell with no tabs", () => {
    expect(isStartState(withShell([null, "shell:x1"], 1), [])).toBe(true);
  });

  it("is not a start state when the session pane holds a session", () => {
    expect(isStartState(withShell(["s1", "shell:x1"], 0), [])).toBe(false);
  });

  it("keeps a shell opened before the restore after the restored session panes", () => {
    const shellPane = { id: "pane-1", sessionId: null, shellId: "x1", size: 50 };

    const layout = restoredLayout(
      { tabs: [], panes: ["s1", "s2"], focusedIndex: 1, launchOrder: ["s2", "s1"] },
      4,
      [shellPane],
    );

    expect(layout.panes.map((p) => p.sessionId)).toEqual(["s1", "s2", null]);
    expect(layout.panes.map((p) => p.shellId ?? null)).toEqual([null, null, "x1"]);
    expect(layout.focusedIndex).toBe(1);
  });
});
