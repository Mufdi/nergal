import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock, focusActive, room } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  focusActive: vi.fn(),
  room: { capacity: 3 },
}));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "toast-1"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => true,
  focusActive,
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => room.capacity }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { commandPaletteOpenAtom, focusZoneAtom } from "@/stores/shortcuts";
import { activePanelViewAtom, tabStateMapAtom } from "@/stores/rightPanel";
import { quakeOpenMapAtom } from "@/stores/quake";
import { flushPendingDeletes, pendingDeleteIds } from "@/stores/pendingDeletes";
import {
  activeSessionIdAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "@/stores/workspace";

function session(id: string, workspaceId = "w1"): Session {
  return {
    id,
    name: id,
    workspace_id: workspaceId,
    worktree_path: `/wt/${id}`,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  };
}

const workspace = (id: string, sessions: Session[]) =>
  ({ id, name: id, repo_path: `/repo/${id}`, sessions, created_at: 1, is_git: true }) as Workspace;

async function call(command: string, args: Record<string, unknown> = {}): Promise<unknown> {
  const handler = ctlHandlers[command];
  if (!handler) throw new Error(`no handler for ${command}`);
  return handler(args);
}

async function refusal(command: string, args: Record<string, unknown> = {}): Promise<string> {
  try {
    await call(command, args);
  } catch (err) {
    return err instanceof Error ? err.name : String(err);
  }
  return "no refusal";
}

const twoPanes = (focusedIndex: number) => ({
  panes: [
    { id: "pane-0", sessionId: "A", size: 50 },
    { id: "pane-1", sessionId: "B", size: 50 },
  ],
  focusedIndex,
  nextPaneId: 2,
});

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  focusActive.mockClear();
  room.capacity = 3;
  vi.stubGlobal("document", {
    querySelector: () => ({
      focus: () => {},
      querySelector: () => null,
      querySelectorAll: () => [],
      removeAttribute: () => {},
      setAttribute: () => {},
    }),
    querySelectorAll: () => [],
    activeElement: null,
  });
  appStore.set(workspacesAtom, [workspace("w1", [session("A"), session("B")]), workspace("w2", [session("C", "w2")])]);
  appStore.set(sessionTabIdsAtom, ["A", "B"]);
  appStore.set(activeSessionIdAtom, "A");
  appStore.set(focusZoneAtom, "terminal");
  appStore.set(activePanelViewAtom, null);
  appStore.set(tabStateMapAtom, {});
  appStore.set(paneLayoutAtom, { panes: [{ id: "pane-0", sessionId: "A", size: 100 }], focusedIndex: 0, nextPaneId: 1 });
});

afterEach(async () => {
  await flushPendingDeletes();
  vi.unstubAllGlobals();
});

describe("sessions inside a delete grace window", () => {
  it("a workspace in its window lists all of its sessions as pending", async () => {
    await call("ui.workspace-delete", { workspace_id: "w1" });

    const pending = (await call("ui.pending-deletes")) as { session_ids: string[]; workspace_ids: string[] };

    expect(pending.workspace_ids).toEqual(["w1"]);
    expect([...pending.session_ids].sort()).toEqual(["A", "B"]);
  });

  it("an upsert does not bring a pending session back or make it look restored", async () => {
    await call("ui.session-delete", { session_id: "B" });

    await call("ui.workspace-upsert", { workspace: workspace("w1", [session("A"), session("B")]) });

    const listed = appStore.get(workspacesAtom).find((w) => w.id === "w1")?.sessions.map((s) => s.id);
    expect(listed).toEqual(["A"]);
    expect(pendingDeleteIds().sessionIds).toContain("B");
  });

  it("an upsert of a workspace in its window shows nothing", async () => {
    await call("ui.workspace-delete", { workspace_id: "w2" });

    const result = await call("ui.workspace-upsert", { workspace: workspace("w2", [session("C", "w2")]) });

    expect(result).toEqual({ shown: false });
    expect(appStore.get(workspacesAtom).some((w) => w.id === "w2")).toBe(false);
    expect(pendingDeleteIds().workspaceIds).toContain("w2");
    expect(pendingDeleteIds().sessionIds).toContain("C");
  });
});

describe("ui.action leaves the active session and the DOM focus alone", () => {
  it.each(["next-tab", "prev-tab"])("%s outside the panel zone is refused and nothing switches", async (id) => {
    appStore.set(sessionTabIdsAtom, ["A", "B"]);

    expect(await refusal("ui.action", { id })).toBe("zone_required");
    expect(await refusal("ui.action", { id, zone: "terminal" })).toBe("zone_required");

    expect(appStore.get(activeSessionIdAtom)).toBe("A");
  });

  it.each([
    ["next-tab", "t2"],
    ["prev-tab", "t3"],
  ])("%s with zone=panel moves to the neighbouring panel tab and keeps the session", async (id, expected) => {
    const tab = (tabId: string) => ({ id: tabId, type: "plan" as const, label: tabId, pinned: false, dirty: false, category: "document" as const });
    appStore.set(tabStateMapAtom, { A: { tabs: [tab("t1"), tab("t2"), tab("t3")], activeTabId: "t1", previewTabId: null } });

    await call("ui.action", { id, zone: "panel" });

    expect(appStore.get(tabStateMapAtom).A.activeTabId).toBe(expected);
    expect(appStore.get(activeSessionIdAtom)).toBe("A");
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("an action that would focus the terminal does not move the DOM focus", async () => {
    await call("ui.action", { id: "open-shell-pane" });

    expect(focusActive).not.toHaveBeenCalled();
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("closing a pane does not refocus the terminal", async () => {
    appStore.set(paneLayoutAtom, twoPanes(1));

    const result = await call("ui.action", { id: "close-pane" });

    expect(result).toMatchObject({ ran: true, effect: true });
    expect(focusActive).not.toHaveBeenCalled();
  });
});

describe("layout scenarios of the spec", () => {
  it("Split needs room: no_room and the layout does not change", async () => {
    room.capacity = 1;
    const before = appStore.get(paneLayoutAtom);

    expect(await refusal("pane.split", { session_id: "B" })).toBe("no_room");

    expect(appStore.get(paneLayoutAtom)).toBe(before);
  });

  it("Close refuses a shell pane", async () => {
    appStore.set(paneLayoutAtom, {
      panes: [
        { id: "pane-0", sessionId: "A", size: 50 },
        { id: "pane-1", sessionId: null, shellId: "sh1", size: 50 },
      ],
      focusedIndex: 1,
      nextPaneId: 2,
    });

    expect(await refusal("pane.close")).toBe("shell_pane");
  });

  it("Focus a pane by direction", async () => {
    appStore.set(paneLayoutAtom, twoPanes(1));

    await call("pane.focus", { direction: "left" });

    expect(appStore.get(paneLayoutAtom).focusedIndex).toBe(0);
  });

  it("Quake shell lifecycle: opening an empty quake terminal adds one ad hoc shell that layout.get lists", async () => {
    await call("quake.set", { open: true });

    const layout = (await call("layout.get")) as { quake: { open: boolean; shells: unknown[] } };
    expect(appStore.get(quakeOpenMapAtom)["A"]).toBe(true);
    expect(layout.quake.open).toBe(true);
    expect(layout.quake.shells).toHaveLength(1);
  });

  it("Zen without a target: the Plan view has none", async () => {
    appStore.set(activePanelViewAtom, "plan");

    expect(await refusal("zen.set", { open: true })).toBe("not_available");
  });

  it("Palette opens and then closes", async () => {
    await call("palette.set", { open: true });
    const opened = appStore.get(commandPaletteOpenAtom);
    await call("palette.set", { open: false });

    expect(opened).toBe(true);
    expect(appStore.get(commandPaletteOpenAtom)).toBe(false);
  });
});

describe("tab.open", () => {
  it("resolves a relative path against the worktree of the target session and ignores a cwd", async () => {
    await call("tab.open", { type: "file", path: "docs/a.md", cwd: "/etc" });

    const tabs = (await call("tab.list")) as { tabs: { id: string }[] };
    expect(tabs.tabs).toHaveLength(1);
    expect(JSON.stringify(tabs)).not.toContain("/etc");
  });
});
