import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "toast-1"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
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
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, paneLayoutAtom, workspacesAtom, type Workspace } from "@/stores/workspace";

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

const shellFocused = {
  panes: [
    { id: "pane-0", sessionId: "A", size: 50 },
    { id: "pane-1", sessionId: null, shellId: "shell-1", size: 50 },
  ],
  focusedIndex: 1,
  nextPaneId: 2,
};

async function refusal(args: Record<string, unknown>): Promise<string | null> {
  try {
    await ctlHandlers["ui.action"](args);
    return null;
  } catch (error) {
    return (error as Error).name;
  }
}

describe("a destructive ui.action never closes a shell pane the dialog did not name", () => {
  beforeEach(() => {
    vi.stubGlobal("document", { querySelector: () => null, activeElement: null });
    appStore.set(workspacesAtom, [workspace]);
    appStore.set(activeSessionIdAtom, "A");
    appStore.set(focusZoneAtom, "terminal");
    appStore.set(paneLayoutAtom, shellFocused);
  });

  afterEach(() => vi.unstubAllGlobals());

  it.each(["close-session", "close-tab", "close-pane"])("A destructive ui.action does not close a shell pane: %s is refused while one is focused", async (id) => {
    expect(await refusal({ id, zone: "terminal" })).toBe("shell_pane");

    expect(appStore.get(paneLayoutAtom)).toBe(shellFocused);
  });

  it("close-tab in the panel zone is not about the shell pane", async () => {
    expect(await refusal({ id: "close-tab", zone: "panel" })).toBeNull();
  });

  it("a focused session pane is closed as before", async () => {
    appStore.set(paneLayoutAtom, { ...shellFocused, focusedIndex: 0 });

    expect(await refusal({ id: "close-pane" })).toBeNull();
  });
});
