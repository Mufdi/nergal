import { beforeEach, describe, expect, it, vi } from "vitest";

const { focusActive } = vi.hoisted(() => ({ focusActive: vi.fn() }));
vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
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

import { appStore } from "./jotaiStore";
import { focusZoneAtom, openPanel, toggleRightPanelAtom } from "./shortcuts";
import { activePanelViewAtom, activeTabAtom, expandRightPanelAtom } from "./rightPanel";
import { activeSessionIdAtom } from "./workspace";

beforeEach(() => {
  focusActive.mockClear();
  appStore.set(activeSessionIdAtom, "open-panel-s1");
  appStore.set(activePanelViewAtom, null);
  appStore.set(focusZoneAtom, "terminal");
});

describe("openPanel", () => {
  it("opens the view and keeps it open when called twice", () => {
    openPanel("git");
    openPanel("git");

    expect(appStore.get(activePanelViewAtom)).toBe("git");
  });

  it("does not toggle a view that is already open", () => {
    appStore.set(activePanelViewAtom, "git");

    openPanel("git");

    expect(appStore.get(activePanelViewAtom)).toBe("git");
  });

  it("Panel open expands a collapsed panel", () => {
    const before = appStore.get(expandRightPanelAtom);

    openPanel("diff");

    expect(appStore.get(expandRightPanelAtom)).toBeGreaterThan(before);
    expect(appStore.get(activePanelViewAtom) ?? appStore.get(activeTabAtom)?.type).toBe("diff");
  });

  it("does not ask the right panel to toggle", () => {
    const before = appStore.get(toggleRightPanelAtom);

    openPanel("plan");

    expect(appStore.get(toggleRightPanelAtom)).toBe(before);
  });

  it("leaves the focus zone and the terminal focus alone when focus is false", () => {
    openPanel("git", { focus: false });

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(focusActive).not.toHaveBeenCalled();
  });
});
