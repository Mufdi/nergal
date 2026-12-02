import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { initialPaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { layoutRestoredAtom, resetLayoutPersistenceForTests, restoreLayoutOnce } from "./layoutPersistence";
import { resetRestoreQueueForTests } from "./restoreQueue";
import { focusZoneAtom } from "./shortcuts";
import {
  expandedWorkspaceIdsAtom,
  paneLayoutAtom,
  sessionLaunchModeAtom,
  sessionTabIdsAtom,
  type Workspace,
} from "./workspace";

const workspaces: Workspace[] = [
  {
    id: "w1",
    name: "w",
    repo_path: "/repo",
    sessions: ["s1"].map((id) => ({
      id,
      name: id,
      workspace_id: "w1",
      worktree_path: null,
      worktree_branch: null,
      merge_target: null,
      status: "idle" as const,
      created_at: 1,
      updated_at: 1,
    })),
    created_at: 1,
    is_git: true,
  },
];

const immediateFrame = (cb: () => void) => cb();

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string) =>
    cmd === "get_session_layout" ? { version: 1, panes: ["s1"], focused_index: 0, tabs: ["s1"] } : undefined,
  );
  appStore.set(paneLayoutAtom, initialPaneLayout());
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(layoutRestoredAtom, false);
  appStore.set(focusZoneAtom, "sidebar");
  appStore.set(sessionLaunchModeAtom, {});
  appStore.set(expandedWorkspaceIdsAtom, null);
  resetLayoutPersistenceForTests();
  resetRestoreQueueForTests();
});

afterEach(() => {
  vi.unstubAllGlobals();
  resetLayoutPersistenceForTests();
  resetRestoreQueueForTests();
});

describe("the restore zone change", () => {
  it("leaves the focus zone alone when a dialog is open", async () => {
    vi.stubGlobal("document", { querySelector: () => ({}) });
    await restoreLayoutOnce(workspaces, immediateFrame);
    expect(appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId)).toEqual(["s1"]);
    expect(appStore.get(focusZoneAtom)).toBe("sidebar");
  });

  it("hands the zone to the terminal when no dialog is open", async () => {
    vi.stubGlobal("document", { querySelector: () => null });
    await restoreLayoutOnce(workspaces, immediateFrame);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });
});
