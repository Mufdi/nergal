import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
const handlers = new Map<string, (payload: never) => void>();
vi.mock("@/lib/tauri", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  listen: () => Promise.resolve(() => {}),
  subscribe: (event: string, handler: (payload: never) => void) => {
    handlers.set(event, handler);
    return () => handlers.delete(event);
  },
}));

import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";
import { focusZoneAtom } from "@/stores/shortcuts";
import { browserNoticeAtom, browserSessionsAtom, type BrowserTab } from "@/stores/browser";
import {
  getPendingFocusTab,
  handleChildKey,
  registerBrowserListeners,
  requestPageFocus,
  resetChildViewsForTest,
} from "./useBrowserChildViews";

function tab(id: string, render?: "webview" | "iframe"): BrowserTab {
  return { id, url: `https://${id}.test/`, back: [], forward: [], reloadKey: 0, cacheBust: 0, label: id, render };
}

function seed(tabs: BrowserTab[], activeTabId: string) {
  appStore.set(activeSessionIdAtom, "s1");
  appStore.set(browserSessionsAtom, { s1: { tabs, activeTabId, mode: "dock", colorScheme: "dark" } });
}

const CTRL_W = { code: "KeyW", key: "w", ctrl: true, shift: false, alt: false, meta: false };

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
  handlers.clear();
  resetChildViewsForTest();
  appStore.set(browserNoticeAtom, null);
});

describe("Ctrl+W from the page", () => {
  it("Keyboard tab activation focuses the new page: the tab that takes over is queued for focus", () => {
    seed([tab("bt-1", "webview"), tab("bt-2", "webview")], "bt-1");
    handleChildKey(appStore, CTRL_W);
    expect(appStore.get(browserSessionsAtom).s1.activeTabId).toBe("bt-2");
    expect(getPendingFocusTab()).toBe("bt-2");
  });

  it("queues nothing when the next tab has no page view yet", () => {
    seed([tab("bt-1", "webview"), tab("bt-2")], "bt-1");
    handleChildKey(appStore, CTRL_W);
    expect(getPendingFocusTab()).toBeNull();
  });
});

describe("requestPageFocus", () => {
  it("queues the tab when its page is not shown yet", () => {
    requestPageFocus("bt-9");
    expect(getPendingFocusTab()).toBe("bt-9");
    expect(invoke).not.toHaveBeenCalled();
  });
});

describe("browser event listeners", () => {
  it("A page that gains focus moves the focus zone to the panel", () => {
    seed([tab("bt-1", "webview")], "bt-1");
    appStore.set(focusZoneAtom, "terminal");
    registerBrowserListeners(appStore);
    handlers.get("browser:page-focus")?.({ tab_id: "bt-1" } as never);
    expect(appStore.get(focusZoneAtom)).toBe("panel");
  });

  it("ignores page focus from an unknown tab", () => {
    seed([tab("bt-1", "webview")], "bt-1");
    appStore.set(focusZoneAtom, "terminal");
    registerBrowserListeners(appStore);
    handlers.get("browser:page-focus")?.({ tab_id: "bt-404" } as never);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("Download is refused: the toolbar shows the spec notice", () => {
    registerBrowserListeners(appStore);
    handlers.get("browser:download-blocked")?.({ tab_id: "bt-1", url: "https://x.test/f" } as never);
    expect(appStore.get(browserNoticeAtom)).toBe("Downloads are not supported in the browser panel");
  });
});
