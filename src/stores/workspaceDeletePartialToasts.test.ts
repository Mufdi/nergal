// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import {
  advance,
  descriptionOf,
  loadToastApp,
  titles,
  toasts,
  toastTitled,
  unmountToasts,
} from "@/test/toastHarness";
import type { Workspace } from "./workspace";

const GRACE_AND_SLACK_MS = 7_000;
const FOLDER = "/repo/.worktrees/nergal/c";

const workspace: Workspace = {
  id: "wpt",
  name: "wpt",
  repo_path: "/repo",
  sessions: [
    {
      id: "S-d",
      name: "sess-dee",
      workspace_id: "wpt",
      worktree_path: "/repo/.worktrees/nergal/d",
      worktree_branch: "nergal/d",
      merge_target: null,
      status: "idle",
      created_at: 100,
      updated_at: 100,
    },
  ],
  created_at: 1,
  is_git: true,
};

describe("a partial workspace delete on the real toast store", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
  });

  afterEach(async () => {
    await unmountToasts();
    vi.useRealTimers();
  });

  it("A partial delete shows every notice", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "delete_workspace") {
        return Promise.reject({
          message: "Workspace kept: sess-dee: uncommitted changes",
          notices: [
            { kind: "branch_kept", message: "Branch nergal/a kept: it has commits only on this machine" },
            {
              kind: "branch_deleted",
              message: "Branch nergal/b deleted. To restore it run: git branch nergal/b S",
            },
            { kind: "worktree_left", message: `could not remove worktree dir ${FOLDER}` },
          ],
        });
      }
      if (cmd === "get_workspaces") return [workspace];
      return null;
    });
    const app = await loadToastApp();
    const { deleteWorkspaceWithGraceAction } = await import("./pendingDeletes");
    const { workspacesAtom } = await import("./workspace");
    await app.show();
    app.store.set(workspacesAtom, [workspace]);

    app.store.set(deleteWorkspaceWithGraceAction, workspace);
    await advance(GRACE_AND_SLACK_MS);

    expect(toasts(), titles().join(", ")).toHaveLength(3);
    toastTitled("Branch kept");
    expect(descriptionOf(toastTitled("Branch deleted"))).toContain("git branch nergal/b S");
    const errors = toasts()
      .map((toast) => descriptionOf(toast) ?? "")
      .filter((text) => text.includes("sess-dee"));
    expect(errors).toHaveLength(1);
    expect(errors[0]).toContain(FOLDER);
    // The first load of the toast region transforms Base UI, which can pass the default timeout.
  }, 30_000);
});
