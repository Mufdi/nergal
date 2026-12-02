import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "toast-id"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { addAndPlaceSessionAction, openSessionAction } from "./sessionPlacement";
import { freshSessionsAtom, paneLayoutAtom, sessionTabIdsAtom, workspacesAtom, type Session, type Workspace } from "./workspace";

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

const session = (id: string): Session => ({
  id,
  name: id,
  workspace_id: "w1",
  worktree_path: null,
  worktree_branch: null,
  merge_target: null,
  status: "idle",
  created_at: 1,
  updated_at: 1,
});

beforeEach(() => {
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(workspacesAtom, [
    { id: "w1", name: "w1", repo_path: "repo", sessions: [], created_at: 1, is_git: true } as Workspace,
  ]);
  appStore.set(freshSessionsAtom, new Set());
});

describe("openSessionAction result", () => {
  it("a replace in the focused pane is not reported as focusing an existing pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    const result = appStore.set(openSessionAction, { sessionId: "s3", placement: "focused", capacity: 2 });
    expect(result).toBe("replaced");
  });

  it("opening beside a session already in a pane still reports focused", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    const result = appStore.set(openSessionAction, { sessionId: "s2", placement: "beside", capacity: 2 });
    expect(result).toBe("focused");
  });
});

describe("addAndPlaceSessionAction fresh set", () => {
  it("a session created in the focused pane starts fresh", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(addAndPlaceSessionAction, { session: session("s9"), placement: "focused", capacity: 2 });
    expect(appStore.get(freshSessionsAtom).has("s9")).toBe(true);
  });

  it("a session created beside without room starts fresh", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(addAndPlaceSessionAction, { session: session("s9"), placement: "beside", capacity: 2 });
    expect(appStore.get(freshSessionsAtom).has("s9")).toBe(true);
  });
});
