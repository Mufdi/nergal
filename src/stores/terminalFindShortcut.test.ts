import { beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
const invokeMock = vi.hoisted(() => vi.fn());
const terminalMock = vi.hoisted(() => ({
  focusActive: vi.fn(),
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
  hasFindEntry: vi.fn((_region: string) => false),
  openTerminalFind: vi.fn((_region: string) => {}),
}));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => terminalMock);
vi.mock("@/components/terminal/paneRoom", () => ({
  measurePaneCapacity: () => 3,
}));

import { validateCombo } from "@/lib/keymap";
import { appStore } from "./jotaiStore";
import { focusZoneAtom, shortcutRegistryAtom, type FocusZone } from "./shortcuts";

const registry = () => appStore.get(shortcutRegistryAtom);
const ownersOf = (keys: string) =>
  registry()
    .filter((a) => a.keys.toLowerCase() === keys)
    .map((a) => a.id);

function press(zone: FocusZone, entries: { quake?: boolean; center?: boolean }) {
  appStore.set(focusZoneAtom, zone);
  terminalMock.hasFindEntry.mockImplementation((region: string) =>
    region === "quake" ? !!entries.quake : !!entries.center,
  );
  registry().find((a) => a.id === "terminal-find")?.handler();
}

beforeEach(() => {
  terminalMock.openTerminalFind.mockClear();
  terminalMock.hasFindEntry.mockReset();
});

describe("find and files bindings", () => {
  it("gives ctrl+shift+f to terminal-find alone and moves Files to the leader", () => {
    expect(ownersOf("ctrl+shift+f")).toEqual(["terminal-find"]);
    expect(ownersOf("leader shift+f")).toEqual(["open-files"]);
    expect(ownersOf("leader f")).toEqual(["toggle-reading-mode"]);
  });

  it("accepts leader shift+f for open-files in the keymap validator", () => {
    expect(validateCombo("leader shift+f", "open-files", registry())).toEqual({ ok: true });
  });
});

describe("terminal-find handler", () => {
  it("from the right panel moves the zone to the terminal and opens the center bar", () => {
    press("panel", { center: true });

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(terminalMock.openTerminalFind).toHaveBeenCalledExactlyOnceWith("center");
  });

  it("from the quake zone opens the quake bar and leaves the zone", () => {
    press("quake", { quake: true, center: true });

    expect(appStore.get(focusZoneAtom)).toBe("quake");
    expect(terminalMock.openTerminalFind).toHaveBeenCalledExactlyOnceWith("quake");
  });

  it("with no terminal at all changes no zone and opens nothing", () => {
    press("panel", {});

    expect(appStore.get(focusZoneAtom)).toBe("panel");
    expect(terminalMock.openTerminalFind).not.toHaveBeenCalled();
  });
});
