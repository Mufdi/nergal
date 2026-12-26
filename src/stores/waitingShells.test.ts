import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const listeners = vi.hoisted(() => ({ byEvent: {} as Record<string, ((payload: string) => void)[]> }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: (event: string, cb: (payload: string) => void) => {
    (listeners.byEvent[event] ??= []).push(cb);
    return Promise.resolve(() => {});
  },
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive: vi.fn(),
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  destroy: vi.fn(),
  dropShellEntry: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 2 }));

import type { PaneLayout } from "@/lib/paneLayout";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { appStore } from "./jotaiStore";
import { setShellDisposer } from "./shellPanes";
import { unplacedShellIdsAtom } from "./shellReattach";
import { focusZoneAtom, shortcutRegistryAtom } from "./shortcuts";
import { paneLayoutAtom, sessionTabIdsAtom } from "./workspace";

function layout(specs: string[]): PaneLayout {
  return {
    panes: specs.map((spec, i) => {
      const base = { id: `pane-${i}`, size: 100 / specs.length };
      return spec.startsWith("shell:")
        ? { ...base, sessionId: null, shellId: spec.slice(6) }
        : { ...base, sessionId: spec };
    }),
    focusedIndex: 0,
    nextPaneId: specs.length,
  };
}

function pressOpenShellPane() {
  const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === "open-shell-pane");
  expect(action).toBeDefined();
  action!.handler();
}

const panes = () => appStore.get(paneLayoutAtom).panes.map((p) => (p.shellId ? `shell:${p.shellId}` : p.sessionId));
const waiting = () => appStore.get(unplacedShellIdsAtom);

beforeEach(() => {
  resetFakeToast();
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  setShellDisposer(vi.fn());
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(focusZoneAtom, "terminal");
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
    querySelector: () => element,
    querySelectorAll: () => [],
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  setShellDisposer(null);
});

describe("Open shell pane returns to a waiting shell first", () => {
  it("Alt+} shows the oldest waiting shell", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(unplacedShellIdsAtom, ["x2", "x3"]);

    pressOpenShellPane();

    expect(panes()).toEqual(["s1", "shell:x2"]);
    expect(waiting()).toEqual(["x3"]);
  });

  it("No room keeps the shell waiting", () => {
    const before = layout(["s1", "shell:x1"]);
    appStore.set(paneLayoutAtom, before);
    appStore.set(unplacedShellIdsAtom, ["x2"]);

    pressOpenShellPane();

    expect(appStore.get(paneLayoutAtom)).toEqual(before);
    expect(waiting()).toEqual(["x2"]);
    expect(fakeToast.raised).toContainEqual(expect.objectContaining({ message: "No room for another pane" }));
  });

  it("A waiting shell that exits is killed", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(unplacedShellIdsAtom, ["x2", "x3"]);

    for (const cb of listeners.byEvent["shell:exited"] ?? []) cb("free::x2");

    expect(waiting()).toEqual(["x3"]);
    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "free", shellId: "x2" });
  });
});
