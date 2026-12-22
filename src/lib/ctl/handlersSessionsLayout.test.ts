import { beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock, focusActive } = vi.hoisted(() => ({ invokeMock: vi.fn(), focusActive: vi.fn() }));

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
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { sidebarCollapsedAtom } from "@/stores/layout";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activePanelViewAtom, tabStateMapAtom } from "@/stores/rightPanel";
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
    worktree_path: id === "root" ? null : `/wt/${id}`,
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

beforeEach(() => {
  invokeMock.mockReset();
  focusActive.mockClear();
  appStore.set(workspacesAtom, [workspace("w1", [session("A"), session("B")]), workspace("w2", [])]);
  appStore.set(sessionTabIdsAtom, ["A", "B"]);
  appStore.set(activeSessionIdAtom, "A");
  appStore.set(focusZoneAtom, "terminal");
  appStore.set(activePanelViewAtom, null);
  appStore.set(sidebarCollapsedAtom, false);
});

describe("internal workspace and session handlers", () => {
  it("ui.workspace-upsert adds a workspace and replaces one with the same id", async () => {
    await call("ui.workspace-upsert", { workspace: workspace("w3", []) });
    await call("ui.workspace-upsert", { workspace: { ...workspace("w3", []), name: "renamed" } });

    const all = appStore.get(workspacesAtom);
    expect(all.filter((w) => w.id === "w3")).toHaveLength(1);
    expect(all.find((w) => w.id === "w3")?.name).toBe("renamed");
  });

  it("ui.workspaces-reordered applies the new order", async () => {
    await call("ui.workspaces-reordered", { ordered_ids: ["w2", "w1"] });

    expect(appStore.get(workspacesAtom).map((w) => w.id)).toEqual(["w2", "w1"]);
  });

  it("ui.session-renamed updates the name in the window", async () => {
    await call("ui.session-renamed", { session_id: "A", name: "parser tests" });

    const renamed = appStore.get(workspacesAtom).flatMap((w) => w.sessions).find((s) => s.id === "A");
    expect(renamed?.name).toBe("parser tests");
  });

  it("ui.session-delete schedules the soft delete and refuses a session the window does not list", async () => {
    const scheduled = await call("ui.session-delete", { session_id: "B" });
    const missing = await refusal("ui.session-delete", { session_id: "S9" });

    expect(scheduled).toMatchObject({ scheduled: true });
    expect(missing).toBe("not_in_window");
  });

  it("ui.workspace-delete schedules the soft delete and refuses an unknown workspace", async () => {
    const scheduled = await call("ui.workspace-delete", { workspace_id: "w2" });
    const missing = await refusal("ui.workspace-delete", { workspace_id: "w9" });

    expect(scheduled).toMatchObject({ scheduled: true });
    expect(missing).toBe("not_in_window");
  });

  it("ui.pending-deletes lists the targets inside their grace window", async () => {
    await call("ui.session-delete", { session_id: "B" });

    const pending = (await call("ui.pending-deletes")) as { session_ids: string[]; workspace_ids: string[] };

    expect(pending.session_ids).toContain("B");
    expect(pending.workspace_ids).toEqual([]);
  });

  it("ui.openspec-retarget has a handler", () => {
    expect(typeof ctlHandlers["ui.openspec-retarget"]).toBe("function");
  });
});

describe("layout handlers", () => {
  it("Layout snapshot", async () => {
    appStore.set(paneLayoutAtom, {
      panes: [
        { id: "pane-0", sessionId: "A", size: 50 },
        { id: "pane-1", sessionId: "B", size: 50 },
      ],
      focusedIndex: 1,
      nextPaneId: 2,
    });
    appStore.set(activePanelViewAtom, "git");
    appStore.set(sidebarCollapsedAtom, true);

    const layout = (await call("layout.get")) as Record<string, any>;

    expect(layout.active_session_id).toBe("B");
    expect(layout.panes).toHaveLength(2);
    expect(layout.panes[1]).toMatchObject({ index: 1, kind: "session", id: "B", focused: true });
    expect(layout.right_panel.view).toBe("git");
    expect(layout.sidebar.collapsed).toBe(true);
    expect(layout.quake.open).toBe(false);
    expect(layout.focus_zone).toBe("terminal");
  });

  it("Panel open does not toggle", async () => {
    await call("panel.open", { view: "git" });
    await call("panel.open", { view: "git" });

    expect(appStore.get(activePanelViewAtom)).toBe("git");
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(focusActive).not.toHaveBeenCalled();
  });

  it.each(["clickup", "agentactivity"])("panel.open refuses the view %s", async (view) => {
    expect(await refusal("panel.open", { view })).toBe("unknown_view");
  });

  it("Dirty tab is protected", async () => {
    await call("tab.open", { type: "file", path: "/repo/w1/docs/design.md" });
    const listed = (await call("tab.list")) as { tabs: { id: string }[] };
    const id = listed.tabs[0].id;
    const { setDirtyAction } = await import("@/stores/rightPanel");
    appStore.set(setDirtyAction, { tabId: id, dirty: true });

    const protectedClose = await refusal("tab.close", { tab_id: id });
    await call("tab.close", { tab_id: id, discard: true });

    expect(protectedClose).toBe("tab_dirty");
    expect(((await call("tab.list")) as { tabs: unknown[] }).tabs).toHaveLength(0);
  });

  it("Open and reopen a tab", async () => {
    await call("tab.open", { type: "file", path: "/repo/w1/docs/design.md" });
    await call("tab.close", {});

    await call("tab.reopen");

    expect(((await call("tab.list")) as { tabs: unknown[] }).tabs).toHaveLength(1);
  });

  it("tab.reopen with nothing closed reports nothing_to_reopen", async () => {
    expect(await refusal("tab.reopen")).toBe("nothing_to_reopen");
  });

  it("pane.focus with an unknown target reports no_such_pane", async () => {
    expect(await refusal("pane.focus", { index: 9 })).toBe("no_such_pane");
  });

  it("pane.close with one pane reports last_pane", async () => {
    appStore.set(paneLayoutAtom, { panes: [{ id: "pane-0", sessionId: "A", size: 100 }], focusedIndex: 0, nextPaneId: 1 });

    expect(await refusal("pane.close", {})).toBe("last_pane");
  });

  it("quake.shell-close with an unknown shell reports no_such_shell", async () => {
    expect(await refusal("quake.shell-close", { shell_id: "ghost" })).toBe("no_such_shell");
  });

  it("settings.open and palette.set have handlers", () => {
    for (const name of ["settings.open", "settings.close", "palette.set", "zen.set", "layout.set", "pane.split"]) {
      expect(typeof ctlHandlers[name], name).toBe("function");
    }
  });
});

describe("ui.action", () => {
  it("Open the Git view by id", async () => {
    const result = await call("ui.action", { id: "open-git" });

    expect(result).toMatchObject({ id: "open-git", ran: true });
    expect(appStore.get(activePanelViewAtom)).toBe("git");
  });

  it("Target the active session", async () => {
    await call("ui.action", { id: "open-diff", session_id: "A" });

    expect(appStore.get(activePanelViewAtom)).toBe("diff");
    expect(appStore.get(activeSessionIdAtom)).toBe("A");
  });

  it("Zone makes a tab action deterministic", async () => {
    const tab = (id: string) => ({ id, type: "plan" as const, label: id, pinned: false, dirty: false, category: "document" as const });
    appStore.set(tabStateMapAtom, { A: { tabs: [tab("t1"), tab("t2")], activeTabId: "t1", previewTabId: null } });
    appStore.set(focusZoneAtom, "terminal");

    await call("ui.action", { id: "next-tab", zone: "panel" });

    expect(appStore.get(tabStateMapAtom).A.activeTabId).toBe("t2");
  });

  it("A tab cycle outside the panel is refused", async () => {
    expect(await refusal("ui.action", { id: "next-tab" })).toBe("zone_required");

    expect(appStore.get(activeSessionIdAtom)).toBe("A");
  });

  it("Other session is refused", async () => {
    const error = await call("ui.action", { id: "open-diff", session_id: "B" }).then(
      () => null,
      (err: Error) => err,
    );

    expect(error?.name).toBe("not_active");
    expect(error?.message).toContain("session.open");
    expect(appStore.get(activeSessionIdAtom)).toBe("A");
  });

  it("Focus zone is restored", async () => {
    await call("ui.action", { id: "next-tab", zone: "panel" });

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("Action with no effect", async () => {
    const result = (await call("ui.action", { id: "toggle-ports" })) as { ran: boolean; effect: boolean; reason?: string };

    expect(result.ran).toBe(true);
    expect(result.effect).toBe(false);
    expect(result.reason).toBeTruthy();
  });

  it("an unknown id is refused as unknown_action", async () => {
    expect(await refusal("ui.action", { id: "teleport" })).toBe("unknown_action");
  });
});
