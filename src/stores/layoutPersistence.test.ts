import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { initialPaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import {
  flushLayoutSave,
  hasPendingLayoutSave,
  layoutRestoredAtom,
  resetLayoutPersistenceForTests,
  restoreLayoutOnce,
  startLayoutPersistence,
} from "./layoutPersistence";
import { closePaneAction, setPaneSizesAction } from "./panes";
import { queuedLaunchIdsAtom, resetRestoreQueueForTests, restoreLaunchQueue } from "./restoreQueue";
import { focusZoneAtom } from "./shortcuts";
import {
  activeSessionIdAtom,
  expandedWorkspaceIdsAtom,
  paneLayoutAtom,
  sessionLaunchModeAtom,
  sessionTabIdsAtom,
  type Session,
  type Workspace,
} from "./workspace";

function session(id: string): Session {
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

const workspaces: Workspace[] = [
  {
    id: "w1",
    name: "w",
    repo_path: "/repo",
    sessions: ["s1", "s2", "s3", "s7"].map(session),
    created_at: 1,
    is_git: true,
  },
];

const immediateFrame = (cb: () => void) => cb();

function saveCalls() {
  return invokeMock.mock.calls.filter((c) => c[0] === "save_session_layout");
}

function respondWith(saved: unknown) {
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === "get_session_layout") return saved;
    return undefined;
  });
}

function twoPanes() {
  appStore.set(paneLayoutAtom, {
    panes: [
      { id: "pane-0", sessionId: "s1", size: 50 },
      { id: "pane-1", sessionId: "s2", size: 50 },
    ],
    focusedIndex: 0,
    nextPaneId: 2,
  });
}

let stop: () => void;

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  respondWith(null);
  appStore.set(paneLayoutAtom, initialPaneLayout());
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(layoutRestoredAtom, false);
  appStore.set(focusZoneAtom, "sidebar");
  appStore.set(sessionLaunchModeAtom, {});
  appStore.set(expandedWorkspaceIdsAtom, null);
  resetLayoutPersistenceForTests();
  resetRestoreQueueForTests();
  stop = startLayoutPersistence();
});

afterEach(() => {
  stop();
  resetLayoutPersistenceForTests();
  resetRestoreQueueForTests();
  vi.useRealTimers();
});

describe("saving", () => {
  it("does not save before the restore", async () => {
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(1000);
    expect(saveCalls()).toHaveLength(0);
  });

  it("saves once, 500 ms after the second of two quick changes", async () => {
    appStore.set(layoutRestoredAtom, true);
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(200);
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    await vi.advanceTimersByTimeAsync(499);
    expect(saveCalls()).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(saveCalls()).toHaveLength(1);
    expect(saveCalls()[0][1]).toEqual({
      layout: { version: 1, panes: [], focused_index: 0, tabs: ["s1", "s2"] },
    });
  });

  it("does not save an unchanged layout again", async () => {
    appStore.set(layoutRestoredAtom, true);
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(500);
    expect(saveCalls()).toHaveLength(1);
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(1000);
    expect(saveCalls()).toHaveLength(1);
  });

  it("does not save a drag", async () => {
    appStore.set(layoutRestoredAtom, true);
    twoPanes();
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    await vi.advanceTimersByTimeAsync(500);
    expect(saveCalls()).toHaveLength(1);
    appStore.set(setPaneSizesAction, { "pane-0": 65, "pane-1": 35 });
    await vi.advanceTimersByTimeAsync(1000);
    expect(saveCalls()).toHaveLength(1);
  });
});

describe("closing the window", () => {
  it("saves a pending change at once and clears the timer", async () => {
    appStore.set(layoutRestoredAtom, true);
    appStore.set(sessionTabIdsAtom, ["s2", "s1"]);
    await vi.advanceTimersByTimeAsync(100);
    expect(hasPendingLayoutSave()).toBe(true);
    await flushLayoutSave();
    expect(saveCalls()).toHaveLength(1);
    expect(saveCalls()[0][1]).toEqual({
      layout: { version: 1, panes: [], focused_index: 0, tabs: ["s2", "s1"] },
    });
    await vi.advanceTimersByTimeAsync(1000);
    expect(saveCalls()).toHaveLength(1);
    expect(hasPendingLayoutSave()).toBe(false);
  });

  it("waits for a save in flight", async () => {
    let finish!: () => void;
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd !== "save_session_layout") return Promise.resolve(null);
      return new Promise<void>((resolve) => {
        finish = resolve;
      });
    });
    appStore.set(layoutRestoredAtom, true);
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(500);
    expect(saveCalls()).toHaveLength(1);
    expect(hasPendingLayoutSave()).toBe(true);

    let closed = false;
    void flushLayoutSave().then(() => {
      closed = true;
    });
    await vi.advanceTimersByTimeAsync(0);
    expect(closed).toBe(false);
    expect(hasPendingLayoutSave()).toBe(true);

    finish();
    await vi.advanceTimersByTimeAsync(0);
    expect(closed).toBe(true);
    expect(hasPendingLayoutSave()).toBe(false);
  });

  it("saves nothing during the restore", async () => {
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await expect(flushLayoutSave()).resolves.toBeUndefined();
    expect(saveCalls()).toHaveLength(0);
  });

  it("resolves when the save rejects", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "save_session_layout") throw new Error("db locked");
      return null;
    });
    vi.spyOn(console, "warn").mockImplementation(() => {});
    appStore.set(layoutRestoredAtom, true);
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await expect(flushLayoutSave()).resolves.toBeUndefined();
    expect(saveCalls()).toHaveLength(1);
  });
});

describe("restoring", () => {
  it("restores a full layout", async () => {
    respondWith({ version: 1, panes: ["s1", "s2"], focused_index: 1, tabs: ["s1", "s2", "s3"] });
    await restoreLayoutOnce(workspaces, immediateFrame);
    const layout = appStore.get(paneLayoutAtom);
    expect(layout.panes.map((p) => p.sessionId)).toEqual(["s1", "s2"]);
    expect(layout.panes.map((p) => p.size)).toEqual([50, 50]);
    expect(layout.focusedIndex).toBe(1);
    expect(appStore.get(sessionTabIdsAtom)).toEqual(["s1", "s2", "s3"]);
    expect(appStore.get(sessionLaunchModeAtom)).toEqual({ s1: "continue", s2: "continue" });
    expect(restoreLaunchQueue.queued()).toEqual(["s2", "s1"]);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(appStore.get(expandedWorkspaceIdsAtom)?.has("w1")).toBe(true);
    expect(appStore.get(layoutRestoredAtom)).toBe(true);
  });

  it("runs once", async () => {
    respondWith({ version: 1, panes: ["s1"], focused_index: 0, tabs: ["s1"] });
    await Promise.all([restoreLayoutOnce(workspaces, immediateFrame), restoreLayoutOnce(workspaces, immediateFrame)]);
    await restoreLayoutOnce(workspaces, immediateFrame);
    const reads = invokeMock.mock.calls.filter((c) => c[0] === "get_session_layout");
    expect(reads).toHaveLength(1);
  });

  it("keeps a session opened before the restore and saves it", async () => {
    respondWith({ version: 1, panes: ["s1"], focused_index: 0, tabs: ["s1"] });
    appStore.set(activeSessionIdAtom, "s7");
    await restoreLayoutOnce(workspaces, immediateFrame);
    expect(appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId)).toEqual(["s7"]);
    await vi.advanceTimersByTimeAsync(499);
    expect(saveCalls()).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(saveCalls()).toHaveLength(1);
    expect(saveCalls()[0][1]).toEqual({
      layout: { version: 1, panes: ["s7"], focused_index: 0, tabs: [] },
    });
  });

  it("changes nothing on a first start", async () => {
    const before = appStore.get(paneLayoutAtom);
    await restoreLayoutOnce(workspaces, immediateFrame);
    expect(appStore.get(paneLayoutAtom)).toBe(before);
    expect(appStore.get(sessionTabIdsAtom)).toEqual([]);
    expect(appStore.get(focusZoneAtom)).toBe("sidebar");
    expect(appStore.get(layoutRestoredAtom)).toBe(true);
    await vi.advanceTimersByTimeAsync(1000);
    expect(saveCalls()).toHaveLength(0);
  });

  it("restores nothing when the read fails and still saves later changes", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "get_session_layout") throw new Error("db locked");
      return undefined;
    });
    const before = appStore.get(paneLayoutAtom);
    await expect(restoreLayoutOnce(workspaces, immediateFrame)).resolves.toBeUndefined();
    expect(appStore.get(paneLayoutAtom)).toBe(before);
    expect(appStore.get(sessionTabIdsAtom)).toEqual([]);
    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(500);
    expect(saveCalls()).toHaveLength(1);
  });
});

describe("a queued session that leaves its pane", () => {
  async function restoreTwoPanes() {
    respondWith({ version: 1, panes: ["s1", "s2"], focused_index: 0, tabs: ["s1", "s2"] });
    await restoreLayoutOnce(workspaces, immediateFrame);
    expect(restoreLaunchQueue.queued()).toEqual(["s1", "s2"]);
    expect(appStore.get(queuedLaunchIdsAtom).has("s2")).toBe(true);
  }

  it("leaves the queue when its pane closes", async () => {
    await restoreTwoPanes();
    appStore.set(closePaneAction, 1);
    expect(restoreLaunchQueue.queued()).toEqual(["s1"]);
    expect(appStore.get(queuedLaunchIdsAtom).has("s2")).toBe(false);
  });

  it("leaves the queue when a plain activation replaces it", async () => {
    await restoreTwoPanes();
    appStore.set(activeSessionIdAtom, "s7");
    expect(restoreLaunchQueue.queued()).toEqual(["s2"]);
    expect(appStore.get(sessionTabIdsAtom)).toEqual(["s1", "s2"]);
  });
});
