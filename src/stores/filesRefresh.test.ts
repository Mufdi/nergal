// @vitest-environment happy-dom
import { createStore } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";

type Listener = (payload: unknown) => void;
const fake = vi.hoisted(() => ({
  listeners: new Map<string, (payload: unknown) => void>(),
  git: [] as { path: string; status: string }[],
  hold: null as Promise<void> | null,
  reads: 0,
}));
vi.mock("@/lib/tauri", () => ({
  invoke: async (command: string) => {
    if (command !== "get_session_changed_files") return null;
    fake.reads += 1;
    const answer = [...fake.git];
    await fake.hold;
    return answer;
  },
  listen: async (event: string, handler: Listener) => {
    fake.listeners.set(event, handler);
    return () => {};
  },
  generateId: () => "id",
}));

import { fileMapAtom, loadSessionFilesAtom, worktreeRevisionMapAtom } from "@/stores/files";
import { setupHookListeners } from "@/stores/hooks";

const S = "s1";
let store: ReturnType<typeof createStore>;
const paths = () => (store.get(fileMapAtom)[S] ?? []).map((f) => f.path);
const inGit = (...names: string[]) => {
  fake.git = names.map((name) => ({ path: `/r/${name}`, status: "Edit" }));
};

beforeEach(() => {
  store = createStore();
  fake.hold = null;
  fake.reads = 0;
  inGit();
});

describe("The changed files follow git", () => {
  it("adds a file that a shell command changed and drops one that it restored", async () => {
    inGit("a.ts", "b.ts");
    await store.set(loadSessionFilesAtom, S);
    expect(paths()).toEqual(["/r/a.ts", "/r/b.ts"]);

    inGit("b.ts", "c.ts");
    await store.set(loadSessionFilesAtom, S);
    expect(paths()).toEqual(["/r/b.ts", "/r/c.ts"]);

    inGit();
    await store.set(loadSessionFilesAtom, S);
    expect(paths()).toEqual([]);
  });

  it("keeps a file that git never listed, such as one outside the repository", async () => {
    store.set(fileMapAtom, { [S]: [{ path: "/plans/p.md", tool: "Write", timestamp: 1 }] });
    inGit("a.ts");
    await store.set(loadSessionFilesAtom, S);
    expect(paths()).toEqual(["/plans/p.md", "/r/a.ts"]);
  });

  it("keeps a file that was edited again after git was asked", async () => {
    inGit("a.ts");
    await store.set(loadSessionFilesAtom, S);
    let release = () => {};
    fake.hold = new Promise((resolve) => (release = resolve));
    inGit();
    const answer = store.set(loadSessionFilesAtom, S);
    store.set(fileMapAtom, { [S]: [{ path: "/r/a.ts", tool: "Edit", timestamp: Date.now() + 1 }] });
    release();
    await answer;
    expect(paths()).toEqual(["/r/a.ts"]);
  });

  it("reads once more for every call during a read, and ends with the newest state", async () => {
    inGit("a.ts");
    let release = () => {};
    fake.hold = new Promise((resolve) => (release = resolve));
    const first = store.set(loadSessionFilesAtom, S);
    inGit("b.ts");
    const later = [1, 2, 3].map(() => store.set(loadSessionFilesAtom, S));
    expect(fake.reads).toBe(1);
    release();
    await Promise.all([first, ...later]);
    expect(fake.reads).toBe(2);
    expect(paths()).toEqual(["/r/b.ts"]);
  });

  it("a burst of tools gives one read", async () => {
    await setupHookListeners(store);
    vi.useFakeTimers();
    inGit("a.ts");
    for (const command of ["ls", "touch a.ts", "pwd"]) {
      fake.listeners.get("hook:event")!({
        event_type: "post_tool_use",
        nergal_session_id: S,
        session_id: "c1",
        tool_name: "Bash",
        tool_input: { command },
      });
    }
    await vi.advanceTimersByTimeAsync(1_000);
    vi.useRealTimers();
    expect(fake.reads).toBe(1);
    expect(paths()).toEqual(["/r/a.ts"]);
  });

  it("a finished shell command asks for a new read, an edit with a path does not", async () => {
    await setupHookListeners(store);
    const done = (tool_name: string, tool_input: unknown) =>
      fake.listeners.get("hook:event")!({
        event_type: "post_tool_use",
        nergal_session_id: S,
        session_id: "c1",
        tool_name,
        tool_input,
      });
    done("Edit", { file_path: "/r/a.ts" });
    expect(store.get(worktreeRevisionMapAtom)[S]).toBeUndefined();
    done("Bash", { command: "git checkout ." });
    expect(store.get(worktreeRevisionMapAtom)[S]).toBe(1);
  });
});
