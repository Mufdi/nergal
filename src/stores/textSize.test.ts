import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { invoke } from "@/lib/tauri";
import { configAtom, configLoadedAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom, shortcutRegistryAtom, type FocusZone } from "@/stores/shortcuts";
import { panelTextScaleAtom, terminalFontSizeAtom } from "@/stores/textSize";

function run(id: string, zone: FocusZone) {
  appStore.set(focusZoneAtom, zone);
  const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  expect(action, `${id} is in the registry`).toBeDefined();
  action?.handler();
}

function stored(terminal: number, panel: number) {
  appStore.set(configAtom, (cfg) => ({ ...cfg, terminal_font_size: terminal, panel_text_scale: panel }));
}

beforeEach(() => {
  appStore.set(configLoadedAtom, true);
  vi.mocked(invoke).mockClear();
});

describe("text size limits", () => {
  it("Steps stop at the limits", () => {
    stored(32, 80);

    run("text-size-increase", "terminal");
    run("text-size-decrease", "panel");

    expect(appStore.get(terminalFontSizeAtom)).toBe(32);
    expect(appStore.get(panelTextScaleAtom)).toBe(80);
    expect(invoke).not.toHaveBeenCalledWith("save_config", expect.anything());
  });

  it("A stored value out of range is clamped", () => {
    stored(200, 10);

    expect(appStore.get(terminalFontSizeAtom)).toBe(32);
    expect(appStore.get(panelTextScaleAtom)).toBe(80);
  });
});
