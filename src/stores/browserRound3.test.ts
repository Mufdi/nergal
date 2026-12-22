// @vitest-environment happy-dom
import { createStore } from "jotai";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@/lib/tauri", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

import { shortcutRegistryAtom } from "./shortcuts";
import {
  browserMarkIframeFallbackAction,
  browserSetModeAction,
  browserToggleModeAction,
  browserNavigateAction,
  browserNoticeAtom,
  browserSessionsAtom,
  type BrowserSessionState,
} from "./browser";

function seed(render?: "webview" | "iframe"): BrowserSessionState {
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
        render,
      },
    ],
    activeTabId: "bt-1",
    mode: "dock",
    colorScheme: "dark",
  };
}

describe("browserNavigateAction", () => {
  beforeEach(() => invoke.mockReset());

  it("Navigate via URL bar: a page view keeps its URL until browser:page-event reports it", async () => {
    invoke.mockImplementation(async (cmd: string, args: { url: string }) =>
      cmd === "browser_validate_url" ? args.url : undefined,
    );
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed("webview") });
    await store.set(browserNavigateAction, { sessionId: "s1", url: "https://example.com/typed" });
    expect(invoke).toHaveBeenCalledWith("browser_webview_navigate", {
      tabId: "bt-1",
      url: "https://example.com/typed",
    });
    expect(store.get(browserSessionsAtom).s1.tabs[0].url).toBe("https://example.com/a");
  });

  it("a tab whose page went blank commits the URL so a fresh page view opens", async () => {
    invoke.mockImplementation(async (cmd: string, args: { url: string }) =>
      cmd === "browser_validate_url" ? args.url : undefined,
    );
    const store = createStore();
    const blank = seed("webview");
    blank.tabs[0].url = "about:blank";
    store.set(browserSessionsAtom, { s1: blank });
    await store.set(browserNavigateAction, { sessionId: "s1", url: "https://example.com/again" });
    expect(invoke).not.toHaveBeenCalledWith("browser_webview_navigate", expect.anything());
    expect(store.get(browserSessionsAtom).s1.tabs[0].url).toBe("https://example.com/again");
  });

  it("a tab without a page view still commits the URL, which is what opens its view", async () => {
    invoke.mockImplementation(async (cmd: string, args: { url: string }) =>
      cmd === "browser_validate_url" ? args.url : undefined,
    );
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed() });
    await store.set(browserNavigateAction, { sessionId: "s1", url: "https://example.com/typed" });
    expect(store.get(browserSessionsAtom).s1.tabs[0].url).toBe("https://example.com/typed");
  });
});

describe("browserMarkIframeFallbackAction", () => {
  it("Child creation failure falls back to the iframe with the spec notice", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed("webview") });
    store.set(browserMarkIframeFallbackAction, { sessionId: "s1", tabId: "bt-1" });
    expect(store.get(browserSessionsAtom).s1.tabs[0].render).toBe("iframe");
    expect(store.get(browserNoticeAtom)).toBe(
      "Browser engine unavailable for this tab, using the basic view",
    );
  });
});

describe("browser mode", () => {
  it("Switch from dock to floating", () => {
    const store = createStore();
    const before = seed("webview");
    before.tabs[0].back = ["https://example.com/0"];
    store.set(browserSessionsAtom, { s1: before });

    store.set(browserSetModeAction, { sessionId: "s1", mode: "floating" });

    const after = store.get(browserSessionsAtom).s1;
    expect(after.mode).toBe("floating");
    expect(after.tabs).toEqual(before.tabs);
    expect(after.activeTabId).toBe("bt-1");
  });

  it("Ctrl+Shift+0 on the page moves it to the floating slot", () => {
    const store = createStore();
    store.set(browserSessionsAtom, { s1: seed("webview") });

    store.set(browserToggleModeAction, "s1");
    expect(store.get(browserSessionsAtom).s1.mode).toBe("floating");

    store.set(browserToggleModeAction, "s1");
    expect(store.get(browserSessionsAtom).s1.mode).toBe("dock");
  });

  it("Ctrl+Shift+0 in the toolbar does nothing", () => {
    const registry = createStore().get(shortcutRegistryAtom);

    expect(registry.some((shortcut) => shortcut.keys === "ctrl+shift+0")).toBe(false);
  });
});

describe("dock slot", () => {
  // The first import of the panel can outlast a test's 5 s limit on a loaded machine.
  beforeAll(() => import("@/components/layout/RightPanel"), 60_000);

  it("Dock placeholder when in floating mode", async () => {
    const { createElement } = await import("react");
    const { renderToStaticMarkup } = await import("react-dom/server");
    const { Provider } = await import("jotai");
    const { BrowserDockSlot } = await import("@/components/layout/RightPanel");
    const { activeSessionIdAtom } = await import("./workspace");
    const store = createStore();
    store.set(browserSessionsAtom, { s1: { ...seed("webview"), mode: "floating" } });
    store.set(activeSessionIdAtom, "s1");

    const html = renderToStaticMarkup(createElement(Provider, { store }, createElement(BrowserDockSlot)));

    expect(html).toContain("Browser is in floating mode.");
    expect(html).toContain("Return to dock");
  });
});
