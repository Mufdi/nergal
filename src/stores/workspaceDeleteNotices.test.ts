import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import { appStore } from "./jotaiStore";
import { deleteWorkspaceWithGraceAction } from "./pendingDeletes";
import { workspacesAtom, type Session, type Workspace } from "./workspace";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

const GRACE_AND_SLACK_MS = 7_000;

function session(id: string): Session {
  return {
    id,
    name: id,
    workspace_id: "wdn",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 100,
    updated_at: 100,
  };
}

const sessionA = session("sess-ay");
const sessionB = session("sess-bee");
const workspace: Workspace = {
  id: "wdn",
  name: "wdn",
  repo_path: "/repo",
  sessions: [sessionA, sessionB],
  created_at: 1,
  is_git: true,
};

const kept = (branch: string) => ({
  kind: "branch_kept",
  message: `Branch ${branch} kept: it has commits only on this machine`,
});
const deleted = (branch: string, sha: string) => ({
  kind: "branch_deleted",
  message: `Branch ${branch} deleted. To restore it run: git branch ${branch} ${sha}`,
});

async function deleteAndRunPastGrace() {
  appStore.set(deleteWorkspaceWithGraceAction, workspace);
  await vi.advanceTimersByTimeAsync(GRACE_AND_SLACK_MS);
}

/// The Undo toast carries an action; the toasts of the outcome do not.
const outcomeToasts = () => fakeToast.raised.filter((toast) => !toast.action);

describe("the notices of a workspace delete", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
    resetFakeToast();
    appStore.set(workspacesAtom, [workspace]);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("Many branch notices make two toasts", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "delete_workspace") {
        return [
          kept("nergal/a"),
          deleted("nergal/d", "S1"),
          kept("nergal/b"),
          deleted("nergal/e", "S2"),
          kept("nergal/c"),
        ];
      }
      throw new Error(`unexpected ${cmd}`);
    });

    await deleteAndRunPastGrace();

    expect(outcomeToasts().map((toast) => toast.message).sort()).toEqual([
      "Branches deleted",
      "Branches kept",
    ]);
    const text = (title: string) =>
      String(outcomeToasts().find((toast) => toast.message === title)?.description);
    for (const branch of ["nergal/a", "nergal/b", "nergal/c"]) {
      expect(text("Branches kept")).toContain(branch);
    }
    expect(text("Branches deleted")).toContain("git branch nergal/d S1");
    expect(text("Branches deleted")).toContain("git branch nergal/e S2");
  });

  it("Branch notices survive a partial delete", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "delete_workspace") {
        return Promise.reject({
          message: "Workspace kept: sess-bee: uncommitted changes",
          notices: [deleted("nergal/a", "S")],
        });
      }
      if (cmd === "get_workspaces") return [{ ...workspace, sessions: [sessionB] }];
      throw new Error(`unexpected ${cmd}`);
    });

    await deleteAndRunPastGrace();

    const errors = outcomeToasts().filter((toast) => toast.type === "error");
    expect(errors).toHaveLength(1);
    expect(String(errors[0].description)).toContain("sess-bee");
    const branches = outcomeToasts().filter((toast) => toast.message === "Branch deleted");
    expect(branches).toHaveLength(1);
    expect(String(branches[0].description)).toContain("git branch nergal/a S");
    expect(appStore.get(workspacesAtom).map((w) => w.sessions.map((s) => s.id))).toEqual([
      ["sess-bee"],
    ]);
  });
});
