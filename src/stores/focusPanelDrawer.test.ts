import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive: vi.fn(),
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "./jotaiStore";
import { focusZoneAtom, shortcutRegistryAtom } from "./shortcuts";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("focus-panel with focus inside the annotations drawer", () => {
  let panelEl: { focus: ReturnType<typeof vi.fn>; contains: ReturnType<typeof vi.fn> };

  beforeEach(() => {
    panelEl = { focus: vi.fn(), contains: vi.fn(() => false) };
    const drawerChild = { closest: (sel: string) => (sel === "[data-annotations-drawer]" ? {} : null) };
    vi.stubGlobal("document", {
      activeElement: drawerChild,
      dispatchEvent: vi.fn(),
      querySelector: (selector: string) => (selector === "[data-focus-zone='panel']" ? panelEl : null),
      querySelectorAll: () => [],
    });
    appStore.set(focusZoneAtom, "terminal");
  });

  it("is a no-op", () => {
    const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === "focus-panel");
    action?.handler();
    expect(panelEl.focus).not.toHaveBeenCalled();
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });
});
