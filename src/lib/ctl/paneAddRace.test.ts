import { expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => true,
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { paneLayoutAtom, sessionTabIdsAtom, workspacesAtom, type Workspace } from "@/stores/workspace";

const workspace = {
  id: "w1",
  name: "w1",
  repo_path: "/repo/w1",
  is_git: true,
  created_at: 1,
  sessions: [
    {
      id: "A",
      name: "A",
      workspace_id: "w1",
      worktree_path: "/wt/A",
      worktree_branch: null,
      merge_target: null,
      status: "idle",
      created_at: 1,
      updated_at: 1,
    },
  ],
} as unknown as Workspace;

const onePane = { panes: [{ id: "pane-0", sessionId: "A", size: 100 }], focusedIndex: 0, nextPaneId: 1 };
const withReturnedShell = {
  panes: [
    { id: "pane-0", sessionId: "A", size: 50 },
    { id: "pane-1", sessionId: null, shellId: "x1", size: 50 },
  ],
  focusedIndex: 0,
  nextPaneId: 2,
};

it.each([
  ["pane.open-shell", {}],
  ["pane.split", { session_id: "B" }],
] as const)("%s keeps a shell that got its pane while the command waited", async (command, args) => {
  appStore.set(workspacesAtom, [workspace]);
  appStore.set(sessionTabIdsAtom, ["A", "B"]);
  appStore.set(paneLayoutAtom, onePane);

  const done = ctlHandlers[command]({ ...args });
  appStore.set(paneLayoutAtom, withReturnedShell);
  await done;

  const { panes } = appStore.get(paneLayoutAtom);
  expect(panes).toHaveLength(3);
  expect(panes.map((pane) => pane.shellId)).toContain("x1");
});
