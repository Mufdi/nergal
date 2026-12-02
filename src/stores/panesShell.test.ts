import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const listeners = vi.hoisted(() => ({ byEvent: {} as Record<string, ((payload: string) => void)[]> }));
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
const capacityMock = vi.hoisted(() => ({ value: 3 }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: (event: string, cb: (payload: string) => void) => {
    (listeners.byEvent[event] ??= []).push(cb);
    return Promise.resolve(() => {});
  },
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => terminalMock);
vi.mock("@/components/terminal/paneRoom", () => ({
  measurePaneCapacity: () => capacityMock.value,
}));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { closePaneAction } from "./panes";
import { setShellDisposer } from "./shellPanes";
import { focusZoneAtom, shortcutRegistryAtom } from "./shortcuts";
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

function press(id: string) {
  const found = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  expect(found, `shortcut ${id} is in the registry`).toBeDefined();
  found!.handler();
}

function emitExit(termId: string) {
  for (const cb of listeners.byEvent["shell:exited"] ?? []) cb(termId);
}

function stubDocument() {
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
}

const current = () => appStore.get(paneLayoutAtom);
const sessionsOf = () => current().panes.map((p) => p.sessionId);
const shellsOf = () => current().panes.map((p) => p.shellId ?? null);
const disposer = vi.fn();
const killCalls = () => invokeMock.mock.calls.filter(([cmd]) => cmd === "kill_aux_shell");

beforeEach(() => {
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  Object.values(terminalMock).forEach((fn) => "mockClear" in fn && fn.mockClear());
  disposer.mockClear();
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  capacityMock.value = 3;
  setShellDisposer(disposer);
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(focusZoneAtom, "terminal");
  stubDocument();
});

afterEach(() => {
  vi.unstubAllGlobals();
  setShellDisposer(null);
});

describe("Alt+} opens a shell pane", () => {
  it("opens beside the focused pane with equal sizes", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("open-shell-pane");

    expect(sessionsOf()).toEqual(["s1", null, "s2"]);
    expect(current().focusedIndex).toBe(1);
    expect(current().panes.map((p) => p.size)).toEqual([100 / 3, 100 / 3, 100 / 3]);
    expect(current().panes[1].shellId).toBeTruthy();
  });

  it("refuses with the session no-room toast and spawns nothing", () => {
    capacityMock.value = 2;
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("open-shell-pane");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(shellsOf()).toEqual([null, null]);
    expect(invokeMock.mock.calls.filter(([cmd]) => cmd === "spawn_aux_shell")).toHaveLength(0);
    expect(sileoMock.info).toHaveBeenCalledWith(
      expect.objectContaining({ title: "No room for another pane" }),
    );
  });
});

describe("closing a shell pane kills its shell", () => {
  it("leader u closes the focused shell pane and kills the shell once", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1"], 1));

    press("close-pane");

    expect(sessionsOf()).toEqual(["s1"]);
    expect(current().focusedIndex).toBe(0);
    expect(disposer).toHaveBeenCalledTimes(1);
    expect(disposer).toHaveBeenCalledWith("x1");
    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "free", shellId: "x1" });
  });

  it("a close through closePaneAction also calls the disposer once", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1", "s2"], 0));

    appStore.set(closePaneAction, 1);

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(disposer).toHaveBeenCalledTimes(1);
    expect(disposer).toHaveBeenCalledWith("x1");
  });

  it("does not dispose anything when a session pane closes", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "shell:x1"], 0));

    appStore.set(closePaneAction, 1);

    expect(disposer).not.toHaveBeenCalled();
    expect(killCalls()).toHaveLength(0);
  });
});

describe("shell:exited for a free shell", () => {
  it("closes the pane and kills the shell", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1", "s2"], 0));

    emitExit("free::x1");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(shellsOf()).toEqual([null, null]);
    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "free", shellId: "x1" });
  });

  it("focuses the left neighbor when the focused shell pane exits and refocuses the terminal", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "shell:x1"], 2));

    emitExit("free::x1");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(current().focusedIndex).toBe(1);
    expect(terminalMock.focusActive).toHaveBeenCalled();
  });

  it("ignores the exit of a quake shell id", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "shell:x1"], 1));

    emitExit("s1::shell-1");

    expect(shellsOf()).toEqual([null, "x1"]);
  });
});
