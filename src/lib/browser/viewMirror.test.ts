import { createStore } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
const handlers = new Map<string, (payload: unknown) => void>();
vi.mock("@/lib/tauri", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  listen: async (event: string, handler: (payload: unknown) => void) => {
    handlers.set(event, handler);
    return () => handlers.delete(event);
  },
}));

import { buildMirror } from "./viewMirror";
import { browserSessionsAtom, type BrowserSessionState } from "@/stores/browser";
import {
  browserAgentStateAtom,
  listenAgentState,
  loadAgentAccess,
  startMirrorPush,
} from "@/stores/browserAgent";

function tab(id: string, url: string, title: string, render?: "webview" | "iframe") {
  return { id, url, title, render, back: [], forward: [], reloadKey: 0, cacheBust: 0, label: url };
}

function session(active: string): BrowserSessionState {
  return {
    tabs: [
      tab("bt-1", "http://localhost:8765/", "Home", "webview"),
      tab("bt-2", "https://example.com/docs", "Docs", "webview"),
      tab("bt-3", "http://localhost:3000/", "App", "iframe"),
    ],
    activeTabId: active,
    mode: "dock",
    colorScheme: "dark",
  };
}

describe("buildMirror", () => {
  it("Target follows the user's tab: carries the active id and each tab's id, url, title and render", () => {
    const mirror = buildMirror(session("bt-2"));

    expect(mirror.active_tab_id).toBe("bt-2");
    expect(mirror.tabs).toEqual([
      { tab_id: "bt-1", url: "http://localhost:8765/", title: "Home", render: "webview" },
      { tab_id: "bt-2", url: "https://example.com/docs", title: "Docs", render: "webview" },
      { tab_id: "bt-3", url: "http://localhost:3000/", title: "App", render: "iframe" },
    ]);
  });

  it("changes active_tab_id when the user activates another tab", () => {
    expect(buildMirror(session("bt-1")).active_tab_id).toBe("bt-1");
    expect(buildMirror(session("bt-3")).active_tab_id).toBe("bt-3");
  });
});

describe("mirror push", () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
    handlers.clear();
  });
  afterEach(() => vi.restoreAllMocks());

  it("pushes the mirror from a store subscription with no component mounted and no animation frame", async () => {
    const raf = vi.fn();
    vi.stubGlobal("requestAnimationFrame", raf);
    const store = createStore();
    const stop = startMirrorPush(store);

    store.set(browserSessionsAtom, { s1: session("bt-2") });
    await Promise.resolve();
    await Promise.resolve();

    const calls = invoke.mock.calls.filter(([cmd]) => cmd === "browser_agent_view_set");
    expect(calls).toHaveLength(1);
    expect(calls[0][1]).toMatchObject({ sessionId: "s1" });
    expect(JSON.stringify(calls[0][1])).toContain("bt-2");
    expect(raf).not.toHaveBeenCalled();
    stop();
    vi.unstubAllGlobals();
  });

  it("coalesces several synchronous changes into one push", async () => {
    const store = createStore();
    const stop = startMirrorPush(store);

    store.set(browserSessionsAtom, { s1: session("bt-1") });
    store.set(browserSessionsAtom, { s1: session("bt-2") });
    store.set(browserSessionsAtom, { s1: session("bt-3") });
    await Promise.resolve();
    await Promise.resolve();

    const calls = invoke.mock.calls.filter(([cmd]) => cmd === "browser_agent_view_set");
    expect(calls).toHaveLength(1);
    expect(JSON.stringify(calls[0][1])).toContain("bt-3");
    stop();
  });
});

describe("agent access state", () => {
  beforeEach(() => {
    invoke.mockReset();
    handlers.clear();
  });

  it("Toggle matches the backend after a reload: the state is read from the backend on load", async () => {
    invoke.mockImplementation(async (cmd: string) =>
      cmd === "browser_agent_access_get" ? { enabled: true, state: "idle", lastActionAt: 0 } : undefined,
    );
    const store = createStore();

    await loadAgentAccess(store, "s1");

    expect(invoke).toHaveBeenCalledWith("browser_agent_access_get", expect.objectContaining({ sessionId: "s1" }));
    expect(store.get(browserAgentStateAtom).s1?.enabled).toBe(true);
  });

  it("each browser:agent-state event replaces the frontend state", async () => {
    const store = createStore();
    store.set(browserAgentStateAtom, { s1: { enabled: true, state: "idle", lastActionAt: 0 } });
    await listenAgentState(store);

    handlers.get("browser:agent-state")?.({
      session_id: "s1",
      enabled: false,
      state: "idle",
      last_action_at: 0,
    });

    expect(store.get(browserAgentStateAtom).s1?.enabled).toBe(false);
  });
});
