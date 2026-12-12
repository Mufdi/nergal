import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve()),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "pty") => `${prefix}-test`,
}));

import { openFileTab, type ResolvedPath } from "@/lib/openFileTab";
import { appStore } from "@/stores/jotaiStore";
import { activeTabStateAtom, tabStateMapAtom } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

const S = "session-repeat-click";
const resolved: ResolvedPath = { path: "/work/proj/src/a.ts", rel: "src/a.ts", alias: "/work/proj/src/a.ts", line: 42 };

describe("repeated Ctrl+click on the same line", () => {
  beforeEach(() => {
    appStore.set(activeSessionIdAtom, S);
    appStore.set(tabStateMapAtom, {});
  });

  it("re-activates the tab with an unchanged line so the editor sees no new gotoLine", () => {
    openFileTab({ resolved, sessionId: S, line: 42 });
    appStore.set(tabStateMapAtom, (prev) => ({ ...prev, [S]: { ...prev[S], activeTabId: null } }));
    openFileTab({ resolved, sessionId: S, line: 42 });
    const state = appStore.get(activeTabStateAtom);
    expect(state.tabs).toHaveLength(1);
    expect(state.activeTabId).toBe("file:src/a.ts");
    expect(state.tabs[0].data?.line).toBe(42);
  });
});
