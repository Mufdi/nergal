import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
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
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => terminalMock);
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { parseKeys } from "@/lib/keymap";
import { focusedShellId, paneWalk, type PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { setShellDisposer } from "./shellPanes";
import { focusZoneAtom, shortcutRegistryAtom, type FocusZone } from "./shortcuts";
import { paneLayoutAtom, sessionTabIdsAtom } from "./workspace";

function layout(specs: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: specs.map((spec, i) => {
      const base = { id: `pane-${i}`, size: 100 / specs.length };
      return spec !== null && spec.startsWith("shell:")
        ? { ...base, sessionId: null, shellId: spec.slice(6) }
        : { ...base, sessionId: spec };
    }),
    focusedIndex,
    nextPaneId: specs.length,
  };
}

function entry(id: string) {
  const found = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  expect(found, `shortcut ${id} is in the registry`).toBeDefined();
  return found!;
}

function press(id: string) {
  entry(id).handler();
}

function stubDocument(visibleZones: FocusZone[]) {
  const element = {
    focus: vi.fn(),
    blur: vi.fn(),
    querySelector: () => null,
    querySelectorAll: () => [],
    removeAttribute: vi.fn(),
    setAttribute: vi.fn(),
  };
  vi.stubGlobal("document", {
    activeElement: null,
    dispatchEvent: vi.fn(),
    querySelector: (selector: string) =>
      visibleZones.some((z) => selector === `[data-focus-zone='${z}']`) ? element : null,
    querySelectorAll: () => [],
  });
}

const current = () => appStore.get(paneLayoutAtom);
const sessionsOf = () => current().panes.map((p) => p.sessionId);
const shellsOf = () => current().panes.map((p) => p.shellId ?? null);
const disposer = vi.fn();

beforeEach(() => {
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  Object.values(terminalMock).forEach((fn) => "mockClear" in fn && fn.mockClear());
  disposer.mockClear();
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  setShellDisposer(disposer);
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(focusZoneAtom, "terminal");
  stubDocument(["sidebar", "terminal", "panel"]);
});

afterEach(() => {
  vi.unstubAllGlobals();
  setShellDisposer(null);
});

describe("open-shell-pane registry entry", () => {
  it("is registered on alt+} and unparseable as a plain combo", () => {
    expect(entry("open-shell-pane").keys).toBe("alt+}");
    expect(parseKeys("alt+}")).toBeNull();
  });
});

describe("Alt+Arrow walks through shell panes", () => {
  it("moves through the shell pane in the terminal zone", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1", "s2"], 0));

    press("focus-right");
    expect(current().focusedIndex).toBe(1);

    press("focus-right");
    expect(current().focusedIndex).toBe(2);
  });

  it("paneWalk visits the shell pane", () => {
    expect(paneWalk(layout(["s1", "shell:x1", "s2"], 0), "terminal", 1)).toEqual({
      kind: "pane",
      index: 1,
    });
  });
});

describe("focusedShellId", () => {
  it("returns the shell id to close, or null", () => {
    expect(focusedShellId(layout(["s1", "shell:x1"], 1))).toBe("x1");
    expect(focusedShellId(layout(["s1", "shell:x1"], 0))).toBeNull();
  });
});

describe("close shortcuts on a focused shell pane", () => {
  function expectShellClosed() {
    expect(sessionsOf()).toEqual(["s1"]);
    expect(shellsOf()).toEqual([null]);
    expect(sileoMock.action).not.toHaveBeenCalled();
    expect(disposer).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "free", shellId: "x1" });
    expect(terminalMock.focusActive).toHaveBeenCalled();
  }

  it("leader w closes it", () => {
    appStore.set(sessionTabIdsAtom, ["s1"]);
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1"], 1));

    press("close-session");

    expectShellClosed();
  });

  it("Ctrl+W closes it in the terminal zone", () => {
    appStore.set(sessionTabIdsAtom, ["s1"]);
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1"], 1));

    press("close-tab");

    expectShellClosed();
  });

  it("Ctrl+W in the sidebar zone soft-closes the session and keeps the shell pane", () => {
    appStore.set(sessionTabIdsAtom, ["s1"]);
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1"], 1));
    appStore.set(focusZoneAtom, "sidebar");

    press("close-tab");

    expect(sileoMock.action).toHaveBeenCalledTimes(1);
    expect(shellsOf()).toContain("x1");
    expect(disposer).not.toHaveBeenCalled();
  });
});
