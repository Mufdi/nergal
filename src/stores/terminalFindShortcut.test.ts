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
  it("No collision", () => {
    expect(ownersOf("ctrl+shift+f")).toEqual(["terminal-find"]);
    expect(ownersOf("leader shift+f")).toEqual(["open-files"]);
    expect(ownersOf("leader f")).toEqual(["toggle-reading-mode"]);
  });

  it("Files panel via leader", () => {
    expect(ownersOf("leader shift+f")).toEqual(["open-files"]);
  });

  it("Ctrl+Shift+F no longer opens Files", () => {
    expect(ownersOf("ctrl+shift+f")).not.toContain("open-files");
  });

  it("Integration panel via leader", () => {
    expect(ownersOf("leader l")).toEqual(["open-linear"]);
    expect(ownersOf("leader c")).toEqual(["open-clickup"]);
    expect(ownersOf("leader x")).toEqual(["open-crosssession"]);
  });

  it("Zen via leader 0", () => {
    expect(ownersOf("leader 0")).toEqual(["expand-zen"]);
  });

  it("accepts leader shift+f for open-files in the keymap validator", () => {
    expect(validateCombo("leader shift+f", "open-files", registry())).toEqual({ ok: true });
  });
});

describe("terminal-find handler", () => {
  it("Open the find bar from the terminal zone", () => {
    press("terminal", { center: true });

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(terminalMock.openTerminalFind).toHaveBeenCalledExactlyOnceWith("center");
  });

  it("Open the find bar from another zone", () => {
    press("panel", { center: true });

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(terminalMock.openTerminalFind).toHaveBeenCalledExactlyOnceWith("center");
  });

  it("Open the find bar in the quake shell", () => {
    press("quake", { quake: true, center: true });

    expect(appStore.get(focusZoneAtom)).toBe("quake");
    expect(terminalMock.openTerminalFind).toHaveBeenCalledExactlyOnceWith("quake");
  });

  it("No terminal, no effect", () => {
    press("panel", {});

    expect(appStore.get(focusZoneAtom)).toBe("panel");
    expect(terminalMock.openTerminalFind).not.toHaveBeenCalled();
  });
});
