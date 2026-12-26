// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const disposer = vi.hoisted(() => vi.fn());
const room = vi.hoisted(() => ({ capacity: (): number => 3 }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive: vi.fn(),
  dropShellEntry: vi.fn(),
  destroy: vi.fn(),
  cellCssWidth: () => 8,
}));
// Without the pane row the real measure answers 1.
vi.mock("@/components/terminal/paneRoom", () => ({
  measurePaneCapacity: () => (document.querySelector("[data-pane-row]") ? room.capacity() : 1),
}));

import type { PaneLayout } from "@/lib/paneLayout";
import { initialPaneLayout } from "@/lib/paneLayout";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { configLoadedAtom } from "./config";
import { appStore } from "./jotaiStore";
import { layoutRestoredAtom, resetLayoutPersistenceForTests, restoreLayoutOnce } from "./layoutPersistence";
import { setShellDisposer } from "./shellPanes";
import { reattachFreeShells, resetShellReattachForTests, unplacedShellIdsAtom } from "./shellReattach";
import { paneLayoutAtom, sessionTabIdsAtom, workspacesAtom, type Session, type Workspace } from "./workspace";

const TITLE = "The interface reloaded after a failure";
const APP_URL = "http://localhost/";
const CRASH_URL = "http://localhost/?nergal-reload=crash";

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
    sessions: ["s1", "s2"].map(session),
    created_at: 1,
    is_git: true,
  },
];

function layout(specs: string[], focusedIndex = 0): PaneLayout {
  return {
    panes: specs.map((spec, i) => ({ id: `pane-${i}`, sessionId: spec, size: 100 / specs.length })),
    focusedIndex,
    nextPaneId: specs.length,
  };
}

function withShell(sessionId: string, shellId: string): PaneLayout {
  return {
    panes: [
      { id: "pane-0", sessionId, size: 50 },
      { id: "pane-1", sessionId: null, shellId, size: 50 },
    ],
    focusedIndex: 0,
    nextPaneId: 2,
  };
}

let liveFreeShells: string[];
let savedLayout: Promise<unknown>;
let time: number;

const clock = {
  now: () => time,
  nextFrame: async () => {
    time += 16;
  },
};

const current = () => appStore.get(paneLayoutAtom);
const panes = () => current().panes.map((p) => (p.shellId ? `shell:${p.shellId}` : (p.sessionId ?? "empty")));
const waiting = () => appStore.get(unplacedShellIdsAtom);
const callsOf = (command: string) => invokeMock.mock.calls.filter(([cmd]) => cmd === command);
const listedOwners = () => callsOf("list_aux_shells").map(([, args]) => (args as { sessionId: string }).sessionId);

function mountPaneRow() {
  const row = document.createElement("div");
  row.setAttribute("data-pane-row", "");
  document.body.appendChild(row);
}

function setAddress(url: string) {
  (window as unknown as { happyDOM: { setURL: (u: string) => void } }).happyDOM.setURL(url);
}

beforeEach(() => {
  resetFakeToast();
  resetShellReattachForTests();
  resetLayoutPersistenceForTests();
  liveFreeShells = [];
  savedLayout = Promise.resolve(null);
  time = 0;
  room.capacity = () => 3;
  disposer.mockClear();
  setShellDisposer(disposer);
  invokeMock.mockReset();
  invokeMock.mockImplementation((cmd: string, args?: { sessionId?: string }) => {
    if (cmd === "list_aux_shells") {
      return Promise.resolve(args?.sessionId === "free" ? liveFreeShells.map((id) => `free::${id}`) : []);
    }
    if (cmd === "get_session_layout") return savedLayout;
    return Promise.resolve(undefined);
  });
  setAddress(APP_URL);
  document.body.innerHTML = "";
  mountPaneRow();
  appStore.set(configLoadedAtom, true);
  appStore.set(layoutRestoredAtom, false);
  appStore.set(workspacesAtom, workspaces);
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(unplacedShellIdsAtom, []);
  appStore.set(paneLayoutAtom, layout(["s1"]));
});

describe("Live shells come back after an interface reload", () => {
  it("A reload gives each live shell a pane", async () => {
    liveFreeShells = ["x1", "x2"];

    await reattachFreeShells(clock);

    expect(panes()).toEqual(["s1", "shell:x1", "shell:x2"]);
    expect(current().panes.map((p) => p.size)).toEqual([100 / 3, 100 / 3, 100 / 3]);
    expect(current().focusedIndex).toBe(0);
    expect(callsOf("kill_aux_shell")).toHaveLength(0);
    expect(disposer).not.toHaveBeenCalled();
  });

  it("Shells come back with no saved session pane", async () => {
    appStore.set(paneLayoutAtom, initialPaneLayout());
    liveFreeShells = ["x1"];
    room.capacity = () => 2;

    await reattachFreeShells(clock);

    expect(panes()).toEqual(["empty", "shell:x1"]);
    expect(current().focusedIndex).toBe(0);
  });

  it("Shells that do not fit wait", async () => {
    liveFreeShells = ["x1", "x2", "x3"];
    room.capacity = () => 2;

    await reattachFreeShells(clock);

    expect(panes()).toEqual(["s1", "shell:x1"]);
    expect(waiting()).toEqual(["x2", "x3"]);
    expect(callsOf("kill_aux_shell")).toHaveLength(0);
    expect(disposer).not.toHaveBeenCalled();
  });

  it("A shell already in a pane is not added twice", async () => {
    appStore.set(paneLayoutAtom, withShell("s1", "x1"));
    liveFreeShells = ["x1"];

    await reattachFreeShells(clock);

    expect(listedOwners()).toContain("free");
    expect(panes()).toEqual(["s1", "shell:x1"]);
    expect(waiting()).toEqual([]);
  });

  it("A late config sets the capacity", async () => {
    document.body.innerHTML = "";
    appStore.set(configLoadedAtom, false);
    liveFreeShells = ["x1", "x2"];
    // The default font leaves room for 3 panes, the configured one for 2.
    room.capacity = () => (appStore.get(configLoadedAtom) ? 2 : 3);
    const lateClock = {
      now: clock.now,
      nextFrame: async () => {
        time += 16;
        if (time >= 100 && !document.querySelector("[data-pane-row]")) mountPaneRow();
        if (time >= 200) appStore.set(configLoadedAtom, true);
      },
    };

    await reattachFreeShells(lateClock);

    expect(panes()).toEqual(["s1", "shell:x1"]);
    expect(waiting()).toEqual(["x2"]);
  });

  it("The reattach waits for the restore", async () => {
    appStore.set(paneLayoutAtom, initialPaneLayout());
    liveFreeShells = ["x1"];
    let endRead: (saved: unknown) => void = () => {};
    savedLayout = new Promise((resolve) => {
      endRead = resolve;
    });
    const frame = (cb: () => void) => cb();

    void restoreLayoutOnce(workspaces, frame);
    const done = restoreLayoutOnce(workspaces, frame).then(() => reattachFreeShells(clock));
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(listedOwners()).toEqual([]);

    endRead({ version: 1, panes: ["s1"], focused_index: 0, tabs: ["s1"] });
    await done;

    expect(panes()).toEqual(["s1", "shell:x1"]);
  });

  it("A restart restores no shell", async () => {
    await reattachFreeShells(clock);

    expect(listedOwners()).toContain("free");
    expect(panes()).toEqual(["s1"]);
    expect(waiting()).toEqual([]);
    expect(fakeToast.raised).toEqual([]);
  });
});

describe("Quake shells reattach after a reload", () => {
  it("A load retires ended quake shells", async () => {
    await reattachFreeShells(clock);

    expect(listedOwners().filter((id) => id === "s1")).toHaveLength(1);
    expect(listedOwners().filter((id) => id === "s2")).toHaveLength(1);
  });
});

describe("A crash reload is announced once", () => {
  it("A crash reload shows the notice", async () => {
    setAddress(CRASH_URL);
    expect(window.location.search).toBe("?nergal-reload=crash");

    await reattachFreeShells(clock);

    expect(fakeToast.raised).toHaveLength(1);
    expect(fakeToast.raised[0]).toMatchObject({ message: TITLE, duration: null });
    expect(fakeToast.raised[0].description).toBeUndefined();
    expect(window.location.search).toBe("");
  });

  it("The notice counts two waiting shells", async () => {
    setAddress(CRASH_URL);
    liveFreeShells = ["x1", "x2", "x3"];
    room.capacity = () => 2;

    await reattachFreeShells(clock);

    expect(fakeToast.raised.map((t) => t.description)).toEqual([
      "2 shells are still running without a pane. Close a pane or widen the window, then use Open Shell Pane.",
    ]);
  });

  it("The notice counts one waiting shell", async () => {
    setAddress(CRASH_URL);
    liveFreeShells = ["x1", "x2"];
    room.capacity = () => 2;

    await reattachFreeShells(clock);

    expect(fakeToast.raised.map((t) => t.description)).toEqual([
      "1 shell is still running without a pane. Close a pane or widen the window, then use Open Shell Pane.",
    ]);
  });

  it("A load without a crash shows no notice", async () => {
    await reattachFreeShells(clock);

    expect(listedOwners()).toContain("free");
    expect(fakeToast.raised).toEqual([]);
  });

  it("The notice shows once", async () => {
    setAddress(CRASH_URL);
    await reattachFreeShells(clock);
    expect(fakeToast.raised).toHaveLength(1);

    await reattachFreeShells(clock);

    expect(fakeToast.raised).toHaveLength(1);
  });
});
