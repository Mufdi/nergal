import { beforeEach, describe, expect, it, vi } from "vitest";

const { focusActive } = vi.hoisted(() => ({ focusActive: vi.fn() }));
vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive,
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { browserSessionsAtom, type BrowserSessionState } from "@/stores/browser";
import { focusZoneAtom } from "@/stores/shortcuts";
import {
  activePanelViewAtom,
  activePanelViewMapAtom,
  expandRightPanelAtom,
  rightPanelCollapsedMapAtom,
  tabStateMapAtom,
} from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";
import { browserHandlers } from "./browserHandlers";

const URL_A = "http://localhost:5173/";

function session(tabIds: string[]): BrowserSessionState {
  return {
    tabs: tabIds.map((id) => ({ id, url: URL_A, back: [], forward: [], reloadKey: 0, cacheBust: 0, label: URL_A })),
    activeTabId: tabIds[0] ?? null,
    mode: "dock",
    colorScheme: "dark",
  };
}

async function openTab(sessionId: string) {
  return browserHandlers["browser.tab-open"]({ session_id: sessionId, url: URL_A });
}

beforeEach(() => {
  focusActive.mockClear();
  appStore.set(activeSessionIdAtom, "first-open-s1");
  appStore.set(activePanelViewAtom, "git");
  appStore.set(focusZoneAtom, "terminal");
  appStore.set(rightPanelCollapsedMapAtom, {});
});

describe("browser.tab-open shows the Browser panel only for the first tab", () => {
  it("First agent tab shows the Browser panel", async () => {
    appStore.set(browserSessionsAtom, { "first-open-s1": session([]) });
    const expandsBefore = appStore.get(expandRightPanelAtom);

    await openTab("first-open-s1");

    expect(appStore.get(activePanelViewAtom)).toBe("browser");
    expect(appStore.get(expandRightPanelAtom)).toBe(expandsBefore + 1);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("First agent tab of another session", async () => {
    appStore.set(browserSessionsAtom, { "first-open-s1": session([]), "first-open-s2": session([]) });
    appStore.set(rightPanelCollapsedMapAtom, { "first-open-s2": true });

    await openTab("first-open-s2");

    expect(appStore.get(activePanelViewMapAtom)["first-open-s2"]).toBe("browser");
    expect(appStore.get(rightPanelCollapsedMapAtom)["first-open-s2"]).toBe(false);
    expect(appStore.get(activePanelViewAtom)).toBe("git");
  });

  it("First agent tab of another session that shows a document tab", async () => {
    const planTab = { id: "plan-md", type: "file" as const, label: "plan.md", pinned: false, dirty: false, category: "document" as const };
    appStore.set(browserSessionsAtom, { "first-open-s1": session([]), "first-open-s2": session([]) });
    appStore.set(tabStateMapAtom, { "first-open-s2": { tabs: [planTab], activeTabId: "plan-md", previewTabId: null } });
    appStore.set(activePanelViewMapAtom, { "first-open-s2": "file" });

    await openTab("first-open-s2");

    const state = appStore.get(tabStateMapAtom)["first-open-s2"];
    expect(state.activeTabId).toBeNull();
    expect(state.tabs.map((t) => t.id)).toEqual(["plan-md"]);
    expect(appStore.get(activePanelViewMapAtom)["first-open-s2"]).toBe("browser");
  });

  it("Later agent tabs leave the panel alone", async () => {
    appStore.set(browserSessionsAtom, { "first-open-s1": session(["bt-1"]) });
    const expandsBefore = appStore.get(expandRightPanelAtom);

    await openTab("first-open-s1");

    expect(appStore.get(activePanelViewAtom)).toBe("git");
    expect(appStore.get(expandRightPanelAtom)).toBe(expandsBefore);
  });
});
