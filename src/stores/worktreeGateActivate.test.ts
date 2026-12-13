import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "t"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));

import { appStore } from "./jotaiStore";
import { activateApprovedSession } from "./worktreeGate";
import {
  activeSessionIdAtom,
  freshSessionsAtom,
  paneLayoutAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "./workspace";

function makeSession(id: string): Session {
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
  };
}

const workspace = (sessions: Session[]) =>
  ({ id: "w1", name: "w1", repo_path: "repo", sessions, created_at: 1, is_git: true }) as Workspace;

beforeEach(() => {
  appStore.set(paneLayoutAtom, { panes: [{ id: "pane-0", sessionId: null, size: 100 }], focusedIndex: 0, nextPaneId: 1 });
  appStore.set(freshSessionsAtom, new Set());
  appStore.set(activeSessionIdAtom, null);
});

describe("activateApprovedSession", () => {
  it("create adds the session to its workspace, marks it fresh and activates it", () => {
    appStore.set(workspacesAtom, [workspace([])]);
    activateApprovedSession(appStore, makeSession("s9"), "create", "focused");
    expect(appStore.get(workspacesAtom)[0].sessions.map((s) => s.id)).toEqual(["s9"]);
    expect(appStore.get(freshSessionsAtom).has("s9")).toBe(true);
    expect(appStore.get(activeSessionIdAtom)).toBe("s9");
  });

  it("resume activates the existing session without the fresh mark", () => {
    appStore.set(workspacesAtom, [workspace([makeSession("s1")])]);
    activateApprovedSession(appStore, makeSession("s1"), "resume", "focused");
    expect(appStore.get(workspacesAtom)[0].sessions.map((s) => s.id)).toEqual(["s1"]);
    expect(appStore.get(freshSessionsAtom).has("s1")).toBe(false);
    expect(appStore.get(activeSessionIdAtom)).toBe("s1");
  });
});
