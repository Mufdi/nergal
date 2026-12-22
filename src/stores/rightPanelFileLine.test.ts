import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve()),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "pty") => `${prefix}-test`,
}));

import { activeTabStateAtom, openTabAction } from "./rightPanel";
import { activeSessionIdAtom } from "./workspace";

type Store = ReturnType<typeof createStore>;

function openFile(store: Store, data: Record<string, unknown>, dirty?: boolean) {
  store.set(openTabAction, {
    tab: { id: "file:src/a.ts", type: "file", label: "a.ts", dirty, data },
  });
}

describe("openTabAction for an existing file tab", () => {
  let store: Store;

  beforeEach(() => {
    store = createStore();
    store.set(activeSessionIdAtom, "s1");
  });

  it("Already open file moves to the new line", () => {
    openFile(store, { path: "src/a.ts", sessionId: "s1", line: 10 });
    openFile(store, { path: "src/a.ts", sessionId: "s1", line: 42 });
    const state = store.get(activeTabStateAtom);
    expect(state.tabs).toHaveLength(1);
    expect(state.tabs[0].data?.line).toBe(42);
    expect(state.tabs[0].data?.sessionId).toBe("s1");
    expect(state.activeTabId).toBe("file:src/a.ts");
  });

  it("never replaces the sessionId or the path of the existing tab", () => {
    openFile(store, { path: "src/a.ts", sessionId: "s1", line: 10 });
    openFile(store, { path: "/elsewhere/a.ts", sessionId: "other", line: 11 });
    const data = store.get(activeTabStateAtom).tabs[0].data;
    expect(data).toMatchObject({ path: "src/a.ts", sessionId: "s1", line: 11 });
  });

  it("only activates a dirty tab, keeping its line and data", () => {
    openFile(store, { path: "src/a.ts", sessionId: "s1", line: 10 }, true);
    store.set(openTabAction, { tab: { id: "other:tab", type: "plan", label: "Plan" } });
    openFile(store, { path: "src/a.ts", sessionId: "other", line: 42 });
    const state = store.get(activeTabStateAtom);
    expect(state.tabs.filter((t) => t.type === "file")).toHaveLength(1);
    expect(state.tabs[0].data).toEqual({ path: "src/a.ts", sessionId: "s1", line: 10 });
    expect(state.activeTabId).toBe("file:src/a.ts");
  });
});
