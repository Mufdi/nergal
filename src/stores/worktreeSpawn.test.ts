import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { clickupDetailTaskIdAtom, spawnWorktreeWithTaskAction } from "./clickup";
import { linearDetailIssueIdAtom, spawnWorktreeWithIssueAction } from "./linear";
import { activeSessionIdAtom, workspacesAtom, type Session, type Workspace } from "./workspace";

const workspace = {
  id: "w1",
  name: "W1",
  repo_path: "/repo",
  is_git: true,
  sessions: [{ id: "root", name: "root", workspace_id: "w1" }],
} as unknown as Workspace;

let finish: (ok: boolean) => void;
let calls: number;

beforeEach(() => {
  resetFakeToast();
  calls = 0;
  invokeMock.mockImplementation((command: string) => {
    if (!command.includes("spawn_worktree")) return Promise.resolve(null);
    calls += 1;
    return new Promise((resolve, reject) => {
      finish = (ok) =>
        ok
          ? resolve({ id: `s${calls}`, name: "new", workspace_id: "w1" } as Session)
          : reject(new Error("refused"));
    });
  });
});

function start() {
  const store = createStore();
  store.set(workspacesAtom, [workspace]);
  store.set(activeSessionIdAtom, "root");
  return store;
}

describe.each([
  ["linear", spawnWorktreeWithIssueAction, linearDetailIssueIdAtom],
  ["clickup", spawnWorktreeWithTaskAction, clickupDetailTaskIdAtom],
] as const)("%s worktree start", (_, spawn, detail) => {
  it("A repeated start of an item is ignored", async () => {
    const store = start();

    const first = store.set(spawn, "i1");
    const second = store.set(spawn, "i1");
    expect(calls).toBe(1);
    finish(true);
    await Promise.all([first, second]);
  });

  it.each([true, false])("A finished start can be repeated (success: %s)", async (ok) => {
    const store = start();

    const first = store.set(spawn, "i1");
    finish(ok);
    await first;
    const again = store.set(spawn, "i1");
    expect(calls).toBe(2);
    finish(true);
    await again;
  });

  it("A detail opened during the wait stays open", async () => {
    const store = start();
    store.set(detail, "i1");

    const running = store.set(spawn, "i1");
    store.set(detail, "i2");
    finish(true);
    await running;

    expect(store.get(detail)).toBe("i2");
  });

  it("The detail of the started item closes", async () => {
    const store = start();
    store.set(detail, "i1");

    const running = store.set(spawn, "i1");
    finish(true);
    await running;

    expect(store.get(detail)).toBeNull();
  });
});

describe("linear worktree start progress", () => {
  it("shows a toast that the result replaces", async () => {
    const store = start();

    const running = store.set(spawnWorktreeWithIssueAction, "i1");
    expect(fakeToast.live.map((t) => t.message)).toEqual(["Creating worktree session…"]);
    finish(true);
    await running;

    expect(fakeToast.live.map((t) => t.message)).toEqual(["Worktree session: new"]);
  });
});
