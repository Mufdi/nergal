import { createStore } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@/lib/tauri", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { browserPageEventAction, browserSessionsAtom, type BrowserSessionState } from "./browser";

function seed(): BrowserSessionState {
  return {
    tabs: [
      {
        id: "bt-1",
        url: "https://example.com/a",
        back: [],
        forward: [],
        reloadKey: 0,
        cacheBust: 0,
        label: "example.com",
      },
      {
        id: "bt-2",
        url: "https://other.test/",
        back: [],
        forward: [],
        reloadKey: 0,
        cacheBust: 0,
        label: "other.test",
      },
    ],
    activeTabId: "bt-1",
    mode: "floating",
    colorScheme: "dark",
  };
}

const EVENT = {
  tab_id: "bt-1",
  url: "https://example.com/b",
  title: "Example Domain",
  can_back: true,
};

describe("browserPageEventAction", () => {
  beforeEach(() => invoke.mockReset());

  it("Page-initiated navigation updates the URL bar", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed() });
    store.set(browserPageEventAction, { sessionId: "s1", event: EVENT });
    const tab = store.get(browserSessionsAtom).s1.tabs.find((t) => t.id === "bt-1");
    expect(tab?.url).toBe("https://example.com/b");
    expect(tab?.label).toBe("example.com");
    expect(tab?.canBack).toBe(true);
    expect(tab?.title).toBe("Example Domain");
  });

  it("leaves the other tabs untouched", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed() });
    store.set(browserPageEventAction, { sessionId: "s1", event: EVENT });
    const other = store.get(browserSessionsAtom).s1.tabs.find((t) => t.id === "bt-2");
    expect(other?.url).toBe("https://other.test/");
  });

  it("Navigate via URL bar: applying an event issues no navigation command", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed() });
    store.set(browserPageEventAction, { sessionId: "s1", event: EVENT });
    expect(invoke).not.toHaveBeenCalled();
  });

  it("keeps the session mode so the agent-control handlers still read it", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed() });
    store.set(browserPageEventAction, { sessionId: "s1", event: EVENT });
    expect(store.get(browserSessionsAtom).s1.mode).toBe("floating");
    expect(store.get(browserSessionsAtom).s1.activeTabId).toBe("bt-1");
  });
});
