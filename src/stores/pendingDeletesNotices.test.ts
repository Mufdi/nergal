import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import { appStore } from "./jotaiStore";
import { deleteSessionWithGraceAction, noticeToast } from "./pendingDeletes";
import {
  activeSessionIdAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "./workspace";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

const GRACE_AND_SLACK_MS = 7_000;
const RESTORE = "deleted; restore with git branch nergal/x abc1234";

const target: Session = {
  id: "pdn-a",
  name: "pdn-a",
  workspace_id: "w-pdn",
  worktree_path: "/repo/.worktrees/nergal/x",
  worktree_branch: "nergal/x",
  merge_target: "main",
  status: "idle",
  created_at: 100,
  updated_at: 100,
};

const workspace: Workspace = {
  id: "w-pdn",
  name: "w",
  repo_path: "/repo",
  sessions: [target],
  created_at: 1,
  is_git: true,
};

describe("noticeToast", () => {
  it.each([
    ["worktree_left", "Worktree left on disk", "error"],
    ["branch_kept", "Branch kept", "info"],
    ["branch_deleted", "Branch deleted", "info"],
  ] as const)("maps %s to its title and type", (kind, message, type) => {
    expect(noticeToast({ kind, message: "m" })).toEqual({ message, description: "m", type });
  });
});

describe("a successful session delete that returns notices", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
    resetFakeToast();
    appStore.set(workspacesAtom, [workspace]);
    appStore.set(sessionTabIdsAtom, ["pdn-a"]);
    appStore.set(activeSessionIdAtom, "pdn-a");
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows exactly one info toast titled Branch deleted with the restore command", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "delete_session") return [{ kind: "branch_deleted", message: RESTORE }];
      throw new Error(`unexpected ${cmd}`);
    });

    appStore.set(deleteSessionWithGraceAction, target);
    await vi.advanceTimersByTimeAsync(GRACE_AND_SLACK_MS);

    expect(fakeToast.raised.filter((toast) => toast.type === "info" && !toast.action)).toHaveLength(1);
    expect(fakeToast.raised).toContainEqual(
      expect.objectContaining({ type: "info", message: "Branch deleted", description: RESTORE }),
    );
    expect(fakeToast.raised.filter((toast) => toast.type === "error" && !toast.action)).toHaveLength(0);
  });
});
