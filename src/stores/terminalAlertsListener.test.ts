import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const window = vi.hoisted(() => ({ focused: false }));
const invokeMock = vi.hoisted(() => vi.fn(async (_cmd: string, _args?: unknown) => undefined));

vi.mock("@/lib/tauri", () => ({
  invoke: (...a: [string, unknown?]) => invokeMock(...a),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ isFocused: () => Promise.resolve(window.focused) }),
}));

import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import { setupHookListeners } from "@/stores/hooks";
import { pendingAttentionAtom } from "@/stores/askUser";
import { terminalBellAtom } from "@/stores/terminalAlerts";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";

function sends(): Array<{ title: string; body: string }> {
  return invokeMock.mock.calls
    .filter((c) => c[0] === "send_notification")
    .map((c) => c[1] as { title: string; body: string });
}

function setLevel(level: "all" | "waiting" | "none") {
  appStore.set(configAtom, { ...appStore.get(configAtom), notification_level: level });
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 20));

function alertPayload(over: Record<string, unknown>) {
  return {
    term_key: "S1::x1",
    session_id: "S1",
    pty_id: "P1",
    kind: "notify",
    title: null,
    body: "Tests passed",
    ...over,
  };
}

async function listening() {
  const store = createStore();
  store.set(workspacesAtom, [
    {
      id: "w1",
      name: "w1",
      repo_path: "/repo",
      created_at: 1,
      is_git: true,
      sessions: ["S1", "B"].map((id) => ({
        id,
        name: id === "S1" ? "api-refactor" : "other",
        workspace_id: "w1",
        worktree_path: null,
        worktree_branch: null,
        merge_target: null,
        status: "idle" as const,
        created_at: 1,
        updated_at: 1,
      })),
    },
  ]);
  const unlisteners: UnlistenFn[] = await setupHookListeners(store);
  return { store, stop: () => unlisteners.forEach((u) => u()) };
}

describe("terminal:alert notify", () => {
  beforeEach(() => {
    invokeMock.mockClear();
    window.focused = false;
    setLevel("waiting");
  });

  it("Default level keeps a program notification", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({ body: "Build finished" }));
    await flush();
    expect(sends()).toHaveLength(1);
    expect(sends()[0].body).toBe("Build finished");
    stop();
  });

  it("OSC 9 from a shell", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({ body: "Build done" }));
    await flush();
    expect(sends()).toHaveLength(1);
    expect(sends()[0].body).toBe("Build done");
    stop();
  });

  it("Codex approval request notifies", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({ term_key: "S1", body: "approval-requested" }));
    await flush();
    expect(sends()).toEqual([{ title: "api-refactor", body: "approval-requested" }]);
    stop();
  });

  it("Title defaults to the session name", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({}));
    await flush();
    expect(sends()).toEqual([{ title: "api-refactor", body: "Tests passed" }]);
    stop();
  });

  it("Program title is prefixed with the session name", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({ title: "Deploy", body: "Done" }));
    await flush();
    expect(sends()).toEqual([{ title: "api-refactor · Deploy", body: "Done" }]);
    stop();
  });

  it("an empty body falls back to the title text", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({ title: "Hello world", body: "" }));
    await flush();
    expect(sends()).toEqual([{ title: "api-refactor · Hello world", body: "Hello world" }]);
    stop();
  });

  it("Free shell title", async () => {
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({ term_key: "free::x9", session_id: null }));
    await flush();
    expect(sends()).toEqual([{ title: "Terminal", body: "Tests passed" }]);
    stop();
  });

  it("Level none silences a program notification", async () => {
    setLevel("none");
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({}));
    await flush();
    expect(sends()).toEqual([]);
    stop();
  });

  it("Focused window silences a program notification", async () => {
    setLevel("all");
    window.focused = true;
    const { stop } = await listening();
    handlers["terminal:alert"](alertPayload({}));
    await flush();
    expect(sends()).toEqual([]);
    stop();
  });
});

describe("terminal:alert bell", () => {
  beforeEach(() => {
    invokeMock.mockClear();
    window.focused = false;
    setLevel("all");
  });

  const bell = (over: Record<string, unknown>) =>
    alertPayload({ kind: "bell", body: "", ...over });

  it("BEL is not a notification", async () => {
    const { store, stop } = await listening();
    store.set(activeSessionIdAtom, "S1");
    handlers["terminal:alert"](bell({ term_key: "B::x1", session_id: "B" }));
    await flush();
    expect(Object.keys(store.get(terminalBellAtom))).toEqual(["B"]);
    expect(sends()).toEqual([]);
    store.set(terminalBellAtom, {});
    stop();
  });

  it("Bell in the active session", async () => {
    const { store, stop } = await listening();
    store.set(activeSessionIdAtom, "S1");
    handlers["terminal:alert"](bell({ term_key: "S1", session_id: "S1" }));
    await flush();
    expect(store.get(terminalBellAtom)).toEqual({});
    stop();
  });

  it("Bell in a free shell", async () => {
    const { store, stop } = await listening();
    store.set(activeSessionIdAtom, "S1");
    handlers["terminal:alert"](bell({ term_key: "free::x9", session_id: null }));
    await flush();
    expect(store.get(terminalBellAtom)).toEqual({});
    stop();
  });

  it("a bell does not set attention on the background session", async () => {
    const { store, stop } = await listening();
    store.set(activeSessionIdAtom, "S1");
    handlers["terminal:alert"](bell({ term_key: "B", session_id: "B" }));
    await flush();
    expect(store.get(terminalBellAtom)).toHaveProperty("B");
    expect(store.get(pendingAttentionAtom)).toEqual({});
    store.set(terminalBellAtom, {});
    stop();
  });
});
