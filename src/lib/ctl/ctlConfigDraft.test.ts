import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));
vi.mock("@/components/terminal/terminalService", () => ({ hasTerminal: () => false }));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appearanceHandlers } from "@/lib/ctl/appearanceHandlers";
import { keymapHandlers } from "@/lib/ctl/keymapHandlers";
import { INTERFACE_FONTS, MARKDOWN_FONTS, TERMINAL_FONTS } from "@/lib/themes";
import type { CustomTheme } from "@/lib/types";
import { configAtom, configBaselineAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";

const savedConfigs = () =>
  invokeMock.mock.calls.filter(([cmd]) => cmd === "save_config").map(([, args]) => args.config);

const theme = (id: string): CustomTheme => ({
  id,
  label: id,
  base_id: "v1-dark",
  primary: "#111111",
  fonts: { interface: INTERFACE_FONTS[0].stack, terminal: TERMINAL_FONTS[0].stack, markdown: MARKDOWN_FONTS[0].stack },
});

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
});

describe("ctl config writes never persist the unsaved Settings draft", () => {
  it("keymap.set saves only the requested override and keeps the unsaved draft edit of another action", async () => {
    appStore.set(configBaselineAtom, { ...appStore.get(configBaselineAtom), keymap_overrides: {} });
    appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: { "open-files": "ctrl+alt+u" } });

    await keymapHandlers["keymap.set"]({ action: "open-plan", keys: "ctrl+alt+y" });

    expect(savedConfigs()).toEqual([{ keymap_overrides: { "open-plan": "ctrl+alt+y" } }]);
    expect(appStore.get(configBaselineAtom).keymap_overrides).toEqual({ "open-plan": "ctrl+alt+y" });
    expect(appStore.get(configAtom).keymap_overrides).toEqual({ "open-files": "ctrl+alt+u", "open-plan": "ctrl+alt+y" });
  });

  it("keymap.set refuses a combo taken on disk even when the draft moved it away", async () => {
    appStore.set(configBaselineAtom, { ...appStore.get(configBaselineAtom), keymap_overrides: { "open-files": "ctrl+alt+u" } });
    appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: { "open-files": "ctrl+alt+j" } });

    await expect(keymapHandlers["keymap.set"]({ action: "open-plan", keys: "ctrl+alt+u" })).rejects.toMatchObject({
      name: "keymap_collision",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("keymap.set refuses a combo taken only in the unsaved draft", async () => {
    appStore.set(configBaselineAtom, { ...appStore.get(configBaselineAtom), keymap_overrides: {} });
    appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: { "open-files": "ctrl+alt+u" } });

    await expect(keymapHandlers["keymap.set"]({ action: "open-plan", keys: "ctrl+alt+u" })).rejects.toMatchObject({
      name: "keymap_collision",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("keymap.list reports the saved keys", async () => {
    appStore.set(configBaselineAtom, { ...appStore.get(configBaselineAtom), keymap_overrides: { "open-files": "ctrl+alt+u" } });
    appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: { "open-files": "ctrl+alt+j" } });

    const { shortcuts } = (await keymapHandlers["keymap.list"]({})) as {
      shortcuts: { id: string; keys: string; overridden: boolean }[];
    };
    expect(shortcuts.find((s) => s.id === "open-files")).toMatchObject({ keys: "ctrl+alt+u", overridden: true });
  });

  it("theme.custom-delete reads the saved themes and active theme, not the draft", async () => {
    appStore.set(configBaselineAtom, {
      ...appStore.get(configBaselineAtom),
      custom_themes: [theme("c1")],
      theme_mode: "c1",
    });
    appStore.set(configAtom, {
      ...appStore.get(configAtom),
      custom_themes: [theme("c1"), theme("draft-only")],
      theme_mode: "v1-light",
      preferred_editor: "draft-editor",
    });

    await appearanceHandlers["theme.custom-delete"]({ id: "c1" });

    expect(savedConfigs()).toEqual([{ custom_themes: [], theme_mode: "v1-dark" }]);
    expect(appStore.get(configBaselineAtom).theme_mode).toBe("v1-dark");
    expect(appStore.get(configAtom).custom_themes.map((t) => t.id)).toEqual(["draft-only"]);
    expect(appStore.get(configAtom).theme_mode).toBe("v1-light");
    expect(appStore.get(configAtom).preferred_editor).toBe("draft-editor");
  });
});
