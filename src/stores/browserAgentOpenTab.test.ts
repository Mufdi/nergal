import { createStore } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@/lib/tauri", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import {
  browserAgentOpenTabAction,
  browserNewTabAction,
  browserSessionsAtom,
  type BrowserSessionState,
} from "./browser";

const URL_A = "http://localhost:8765/";

function tab(id: string, url: string) {
  return { id, url, back: [], forward: [], reloadKey: 0, cacheBust: 0, label: url };
}

function seeded(tabs: string[], active: string | null): BrowserSessionState {
  return {
    tabs: tabs.map((id) => tab(id, URL_A)),
    activeTabId: active,
    mode: "dock",
    colorScheme: "dark",
  };
}

describe("browserAgentOpenTabAction", () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async (cmd: string, args: { url: string }) =>
      cmd === "browser_validate_url" ? args.url : undefined,
    );
  });

  it("Open a tab that is already open: the agent opens a second tab and the user's view stays", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seeded(["bt-1"], "bt-1") });

    const id = store.set(browserAgentOpenTabAction, { sessionId: "s1", url: URL_A });

    const state = store.get(browserSessionsAtom).s1;
    expect(state.tabs).toHaveLength(2);
    expect(state.tabs[1].url).toBe(URL_A);
    expect(state.tabs[1].id).toBe(id);
    expect(id).not.toBe("");
    expect(state.activeTabId).toBe("bt-1");
  });

  it("with no tab in the session the first agent-opened tab becomes active", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seeded([], null) });

    const id = store.set(browserAgentOpenTabAction, { sessionId: "s1", url: URL_A });

    expect(store.get(browserSessionsAtom).s1.activeTabId).toBe(id);
    expect(store.get(browserSessionsAtom).s1.tabs).toHaveLength(1);
  });

  it("browserNewTabAction still reuses the tab with the same URL", async () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seeded(["bt-1", "bt-2"], "bt-2") });

    await store.set(browserNewTabAction, { sessionId: "s1", url: URL_A });

    const state = store.get(browserSessionsAtom).s1;
    expect(state.tabs).toHaveLength(2);
    expect(state.activeTabId).toBe("bt-1");
  });
});
