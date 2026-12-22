import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "toast-1"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => true,
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import {
  consumeSettingsSectionRequestAtom,
  settingsFocusOnOpenAtom,
  settingsOpenAtom,
} from "@/stores/config";
import { commandPaletteOpenAtom, paletteArmedAtom, shortcutRegistryAtom } from "@/stores/shortcuts";

describe("settings opened by an agent does not take the keyboard", () => {
  beforeEach(() => {
    appStore.set(settingsOpenAtom, false);
    appStore.set(settingsFocusOnOpenAtom, true);
  });

  it("settings.open opens it without the initial focus", async () => {
    await ctlHandlers["settings.open"]({});

    expect(appStore.get(settingsOpenAtom)).toBe(true);
    expect(appStore.get(settingsFocusOnOpenAtom)).toBe(false);
  });

  it("Settings opens on a section", async () => {
    await ctlHandlers["settings.open"]({ section: "mcp" });

    expect(appStore.get(settingsOpenAtom)).toBe(true);
    expect(appStore.get(settingsFocusOnOpenAtom)).toBe(false);
    expect(appStore.set(consumeSettingsSectionRequestAtom)).toBe("mcp");
    expect(appStore.set(consumeSettingsSectionRequestAtom)).toBeNull();
  });

  it("ui.action open-settings is agent-initiated too", async () => {
    await ctlHandlers["ui.action"]({ id: "open-settings" });

    expect(appStore.get(settingsOpenAtom)).toBe(true);
    expect(appStore.get(settingsFocusOnOpenAtom)).toBe(false);
  });

  it("the shortcut of the user opens it with the initial focus", () => {
    appStore.set(settingsFocusOnOpenAtom, false);

    appStore.get(shortcutRegistryAtom).find((a) => a.id === "open-settings")?.handler();

    expect(appStore.get(settingsOpenAtom)).toBe(true);
    expect(appStore.get(settingsFocusOnOpenAtom)).toBe(true);
  });
});

describe("palette.set while the palette is already in use", () => {
  it("does not disarm an open, armed palette", async () => {
    appStore.set(commandPaletteOpenAtom, true);
    appStore.set(paletteArmedAtom, true);

    await ctlHandlers["palette.set"]({ open: true });

    expect(appStore.get(paletteArmedAtom)).toBe(true);
  });
});
