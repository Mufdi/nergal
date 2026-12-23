import { beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ hasTerminal: () => false }));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { applyConfigUpdate } from "@/lib/configMerge";
import { configAtom } from "@/stores/config";
import {
  activeSessionIdAtom,
  freshSessionsAtom,
  paneLayoutAtom,
  sessionLaunchModeAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "@/stores/workspace";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

function makeSession(id: string, status: Session["status"] = "idle"): Session {
  return {
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status,
    created_at: 1,
    updated_at: 1,
  };
}

const workspace = (sessions: Session[]) =>
  ({ id: "w1", name: "w1", repo_path: "repo", sessions, created_at: 1, is_git: true }) as Workspace;

beforeEach(() => {
  invokeMock.mockReset();
  resetFakeToast();
  appStore.set(paneLayoutAtom, { panes: [{ id: "pane-0", sessionId: null, size: 100 }], focusedIndex: 0, nextPaneId: 1 });
  appStore.set(freshSessionsAtom, new Set());
  appStore.set(activeSessionIdAtom, null);
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(sessionLaunchModeAtom, {});
});

describe("session.open", () => {
  it("an inactive session becomes active and starts in continue mode", async () => {
    appStore.set(workspacesAtom, [workspace([makeSession("S")])]);

    const result = await ctlHandlers["session.open"]({ session_id: "S" });

    expect(result).toEqual({ session_id: "S", opened: "resumed" });
    expect(appStore.get(activeSessionIdAtom)).toBe("S");
    expect(appStore.get(sessionLaunchModeAtom)["S"]).toBe("continue");
  });

  it("an unknown session is an error", async () => {
    appStore.set(workspacesAtom, [workspace([])]);
    await expect(ctlHandlers["session.open"]({ session_id: "nope" })).rejects.toThrow(/nope/);
  });
});

describe("session.activate-new", () => {
  it("Replay after reload opens the fresh session", async () => {
    appStore.set(workspacesAtom, [workspace([])]);

    const result = await ctlHandlers["session.activate-new"]({ session: makeSession("D1"), kind: "create" });

    expect(result).toEqual({ session_id: "D1", kind: "create" });
    expect(appStore.get(workspacesAtom)[0].sessions.map((s) => s.id)).toEqual(["D1"]);
    expect(appStore.get(activeSessionIdAtom)).toBe("D1");
    expect(appStore.get(freshSessionsAtom).has("D1")).toBe(true);
    expect(appStore.get(sessionLaunchModeAtom)["D1"]).not.toBe("continue");
  });
});

describe("session.close", () => {
  it("closes the tab and raises the Session closed toast with Undo", async () => {
    appStore.set(workspacesAtom, [workspace([makeSession("S")])]);
    appStore.set(sessionTabIdsAtom, ["S"]);

    const result = await ctlHandlers["session.close"]({ session_id: "S" });

    expect(result).toEqual({ session_id: "S", closed: true });
    expect(appStore.get(sessionTabIdsAtom)).toEqual([]);
    const actions = fakeToast.raised.filter((toast) => toast.action);
    expect(actions).toHaveLength(1);
    expect(actions[0].message).toBe("Session closed");
    expect(actions[0].action?.label).toMatch(/^Undo/);
  });

  it("a session without a tab answers not_open and changes nothing", async () => {
    appStore.set(workspacesAtom, [workspace([makeSession("S")])]);

    await expect(ctlHandlers["session.close"]({ session_id: "S" })).rejects.toMatchObject({ name: "not_open" });
    expect(fakeToast.raised.filter((toast) => toast.action)).toHaveLength(0);
  });
});

describe("theme.set", () => {
  it("saves only theme_mode and the config:changed that follows reaches the config atom", async () => {
    invokeMock.mockResolvedValue(undefined);
    const before = appStore.get(configAtom);

    await ctlHandlers["theme.set"]({ id: "v1-light" });

    expect(invokeMock).toHaveBeenCalledWith("save_config", { config: { theme_mode: "v1-light" } });
    const next = applyConfigUpdate(
      { config: { ...before, theme_mode: "v1-dark-picked-in-settings" }, baseline: before, rev: 1, loaded: true },
      { rev: 2, config: { ...before, theme_mode: "v1-light" } },
    );
    expect(next.config.theme_mode).toBe("v1-light");
  });

  it("an unknown theme saves nothing", async () => {
    await expect(ctlHandlers["theme.set"]({ id: "neon-pink" })).rejects.toMatchObject({ name: "unknown_theme" });
    expect(invokeMock).not.toHaveBeenCalled();
  });
});
