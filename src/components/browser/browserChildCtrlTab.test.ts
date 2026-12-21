import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@/lib/tauri", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  listen: () => Promise.resolve(() => {}),
  subscribe: () => () => {},
}));

import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";
import { browserSessionsAtom, type BrowserTab } from "@/stores/browser";
import { activeTabIdAtom, tabStateMapAtom } from "@/stores/rightPanel";
import { handleChildKey, resetChildViewsForTest } from "./useBrowserChildViews";

function tab(id: string): BrowserTab {
  return { id, url: `https://${id}.test/`, back: [], forward: [], reloadKey: 0, cacheBust: 0, label: id, render: "webview" };
}

const CTRL_TAB = { code: "Tab", key: "Tab", ctrl: true, shift: false, alt: false, meta: false };
const CTRL_SHIFT_TAB = { ...CTRL_TAB, shift: true };

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
  resetChildViewsForTest();
  appStore.set(activeSessionIdAtom, "s1");
  appStore.set(browserSessionsAtom, {
    s1: { tabs: [tab("bt-1"), tab("bt-2")], activeTabId: "bt-1", mode: "dock", colorScheme: "dark" },
  });
  appStore.set(tabStateMapAtom, { s1: { tabs: [], activeTabId: "panel-tab", previewTabId: null } });
});

describe("Ctrl+Tab in the browser chrome cycles the browser tabs", () => {
  it("Ctrl+Tab from the page activates the second browser tab and leaves the right panel tab alone", () => {
    handleChildKey(appStore, CTRL_TAB);
    expect(appStore.get(browserSessionsAtom).s1.activeTabId).toBe("bt-2");
    expect(appStore.get(activeTabIdAtom)).toBe("panel-tab");
  });

  it("Ctrl+Shift+Tab goes back", () => {
    appStore.set(browserSessionsAtom, {
      s1: { tabs: [tab("bt-1"), tab("bt-2")], activeTabId: "bt-2", mode: "dock", colorScheme: "dark" },
    });
    handleChildKey(appStore, CTRL_SHIFT_TAB);
    expect(appStore.get(browserSessionsAtom).s1.activeTabId).toBe("bt-1");
    expect(appStore.get(activeTabIdAtom)).toBe("panel-tab");
  });
});
