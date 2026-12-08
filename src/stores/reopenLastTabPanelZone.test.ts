import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
const terminalMock = vi.hoisted(() => ({
  focusActive: vi.fn(),
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
  dropShellEntry: vi.fn(),
}));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => terminalMock);
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import type { Tab } from "./rightPanel";
import { pendingSessionClosesAtom, softCloseSessionAction } from "./sessionTabs";
import {
  closedTabsStackAtom,
  focusZoneAtom,
  shortcutRegistryAtom,
  type FocusZone,
} from "./shortcuts";
import { paneLayoutAtom, sessionTabIdsAtom } from "./workspace";

function layout(ids: string[]): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex: 0,
    nextPaneId: ids.length,
  };
}

const closedPanelTab: Tab = {
  id: "plan-1",
  type: "plan",
  label: "Plan",
  pinned: false,
  dirty: false,
  category: "document",
};

function reopenLast() {
  const found = appStore.get(shortcutRegistryAtom).find((a) => a.id === "reopen-tab");
  expect(found, "reopen-tab is in the registry").toBeDefined();
  found!.handler();
}

function setup(zone: FocusZone, stack: Tab[]) {
  appStore.set(paneLayoutAtom, layout(["s1", "s2"]));
  appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
  appStore.set(pendingSessionClosesAtom, []);
  appStore.set(softCloseSessionAction, "s2");
  appStore.set(focusZoneAtom, zone);
  appStore.set(closedTabsStackAtom, stack);
}

const pendingIds = () => appStore.get(pendingSessionClosesAtom).map((p) => p.sessionId);

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
});

describe("reopen-tab handler with a pending session close", () => {
  it("panel zone with an empty closed-tab stack restores the session", () => {
    setup("panel", []);

    reopenLast();

    expect(appStore.get(sessionTabIdsAtom)).toContain("s2");
    expect(pendingIds()).not.toContain("s2");
  });

  it("panel zone with a closed panel tab reopens that tab and keeps the session pending", () => {
    setup("panel", [closedPanelTab]);

    reopenLast();

    expect(appStore.get(closedTabsStackAtom)).toHaveLength(0);
    expect(pendingIds()).toContain("s2");
    expect(appStore.get(sessionTabIdsAtom)).not.toContain("s2");
  });

  it("terminal zone restores the session even with a non-empty closed-tab stack", () => {
    setup("terminal", [closedPanelTab]);

    reopenLast();

    expect(appStore.get(sessionTabIdsAtom)).toContain("s2");
    expect(pendingIds()).not.toContain("s2");
    expect(appStore.get(closedTabsStackAtom)).toHaveLength(1);
  });
});
