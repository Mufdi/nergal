import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/lib/layoutPersistence", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/layoutPersistence")>()),
  planRestore: () => {
    throw new Error("plan exploded");
  },
}));

import { initialPaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import {
  layoutRestoredAtom,
  resetLayoutPersistenceForTests,
  restoreLayoutOnce,
  startLayoutPersistence,
} from "./layoutPersistence";
import { resetRestoreQueueForTests, restoreLaunchQueue } from "./restoreQueue";
import { paneLayoutAtom, sessionTabIdsAtom, type Workspace } from "./workspace";

const workspaces: Workspace[] = [
  { id: "w1", name: "w", repo_path: "/repo", sessions: [], created_at: 1, is_git: true },
];

let stop: () => void;

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string) =>
    cmd === "get_session_layout" ? { version: 1, panes: ["s1"], focused_index: 0, tabs: ["s1"] } : undefined,
  );
  appStore.set(paneLayoutAtom, initialPaneLayout());
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(layoutRestoredAtom, false);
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

describe("a restore error", () => {
  it("restores nothing, queues nothing and keeps saving enabled", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const before = appStore.get(paneLayoutAtom);
    await expect(restoreLayoutOnce(workspaces, (cb) => cb())).resolves.toBeUndefined();
    expect(appStore.get(paneLayoutAtom)).toBe(before);
    expect(appStore.get(sessionTabIdsAtom)).toEqual([]);
    expect(restoreLaunchQueue.queued()).toEqual([]);

    appStore.set(sessionTabIdsAtom, ["s1"]);
    await vi.advanceTimersByTimeAsync(500);
    const saves = invokeMock.mock.calls.filter((c) => c[0] === "save_session_layout");
    expect(saves).toHaveLength(1);
  });
});
