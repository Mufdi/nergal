import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import reasons from "@/lib/ctl/frontend-reasons.json";
import { appearanceHandlers } from "@/lib/ctl/appearanceHandlers";
import { INTERFACE_FONTS, MARKDOWN_FONTS, TERMINAL_FONTS } from "@/lib/themes";
import type { CustomTheme } from "@/lib/types";
import { appStore } from "@/stores/jotaiStore";
import { configAtom, configBaselineAtom } from "@/stores/config";

const existing: CustomTheme = {
  id: "c1",
  label: "Mine",
  base_id: "v1-dark",
  primary: "#111111",
  fonts: {
    interface: INTERFACE_FONTS[0].stack,
    terminal: TERMINAL_FONTS[0].stack,
    markdown: MARKDOWN_FONTS[0].stack,
  },
};

function withConfig(patch: { custom_themes?: CustomTheme[]; theme_mode?: string }) {
  appStore.set(configAtom, { ...appStore.get(configAtom), custom_themes: [], theme_mode: "v1-dark", ...patch });
  appStore.set(configBaselineAtom, { ...appStore.get(configBaselineAtom), custom_themes: [], theme_mode: "v1-dark", ...patch });
}

const savedConfigs = () =>
  invokeMock.mock.calls.filter(([cmd]) => cmd === "save_config").map(([, args]) => args.config);

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  withConfig({});
});

describe("theme.custom-create", () => {
  it("Create from a built-in", async () => {
    const created = (await appearanceHandlers["theme.custom-create"]({
      base_id: "v1-dark",
      primary: "#22d3ee",
    })) as CustomTheme;

    expect(created).toMatchObject({ base_id: "v1-dark", primary: "#22d3ee" });
    expect(typeof created.id).toBe("string");
    expect(created.id).not.toBe("");
    expect(savedConfigs()).toHaveLength(1);
    expect(savedConfigs()[0].custom_themes).toEqual([created]);
  });

  it("keeps the themes that already exist", async () => {
    withConfig({ custom_themes: [existing] });

    const created = (await appearanceHandlers["theme.custom-create"]({ base_id: "v1-dark" })) as CustomTheme;

    expect(savedConfigs()[0].custom_themes).toEqual([existing, created]);
  });

  it("Bad color", async () => {
    await expect(
      appearanceHandlers["theme.custom-create"]({ base_id: "v1-dark", primary: "red; x" }),
    ).rejects.toMatchObject({ name: "invalid_args" });
    expect(savedConfigs()).toEqual([]);
  });

  it("refuses a short hex color", async () => {
    await expect(
      appearanceHandlers["theme.custom-create"]({ base_id: "v1-dark", primary: "#fff" }),
    ).rejects.toMatchObject({ name: "invalid_args" });
  });

  it("Raw font stack is refused", async () => {
    await expect(
      appearanceHandlers["theme.custom-create"]({
        base_id: "v1-dark",
        fonts: { interface: "x}body{display:none" },
      }),
    ).rejects.toMatchObject({ name: "unknown_font" });
    expect(savedConfigs()).toEqual([]);
  });

  it("refuses a font id from the wrong slot", async () => {
    await expect(
      appearanceHandlers["theme.custom-create"]({ base_id: "v1-dark", fonts: { terminal: "inter" } }),
    ).rejects.toMatchObject({ name: "unknown_font" });
  });

  it("refuses a base that is not a built-in theme", async () => {
    withConfig({ custom_themes: [existing] });

    await expect(appearanceHandlers["theme.custom-create"]({ base_id: "c1" })).rejects.toMatchObject({
      name: "unknown_theme",
    });
    await expect(appearanceHandlers["theme.custom-create"]({ base_id: "neon-pink" })).rejects.toMatchObject({
      name: "unknown_theme",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("maps every curated font id to its stack", async () => {
    const slots = [
      ["interface", INTERFACE_FONTS],
      ["terminal", TERMINAL_FONTS],
      ["markdown", MARKDOWN_FONTS],
    ] as const;
    for (const [slot, options] of slots) {
      for (const option of options) {
        const created = (await appearanceHandlers["theme.custom-create"]({
          base_id: "v1-dark",
          fonts: { [slot]: option.id },
        })) as CustomTheme;
        expect(created.fonts[slot], `${slot}:${option.id}`).toBe(option.stack);
      }
    }
  });
});

describe("theme.custom-update", () => {
  it("changes only the given fields", async () => {
    withConfig({ custom_themes: [existing] });

    await appearanceHandlers["theme.custom-update"]({ id: "c1", primary: "#22d3ee" });

    expect(savedConfigs()).toHaveLength(1);
    expect(savedConfigs()[0].custom_themes).toEqual([{ ...existing, primary: "#22d3ee" }]);
  });

  it("maps a font id to its stack on update", async () => {
    withConfig({ custom_themes: [existing] });

    await appearanceHandlers["theme.custom-update"]({ id: "c1", fonts: { terminal: TERMINAL_FONTS[1].id } });

    expect(savedConfigs()[0].custom_themes).toEqual([
      { ...existing, fonts: { ...existing.fonts, terminal: TERMINAL_FONTS[1].stack } },
    ]);
  });

  it("refuses an unknown theme id", async () => {
    await expect(appearanceHandlers["theme.custom-update"]({ id: "nope", label: "x" })).rejects.toMatchObject({
      name: "unknown_theme",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("refuses a bad color and a raw font stack", async () => {
    withConfig({ custom_themes: [existing] });

    await expect(appearanceHandlers["theme.custom-update"]({ id: "c1", primary: "blue" })).rejects.toMatchObject({
      name: "invalid_args",
    });
    await expect(
      appearanceHandlers["theme.custom-update"]({ id: "c1", fonts: { markdown: "Comic Sans" } }),
    ).rejects.toMatchObject({ name: "unknown_font" });
    expect(savedConfigs()).toEqual([]);
  });
});

describe("theme.custom-delete", () => {
  it("Delete the active custom theme", async () => {
    withConfig({ custom_themes: [existing], theme_mode: "c1" });

    await appearanceHandlers["theme.custom-delete"]({ id: "c1" });

    expect(savedConfigs()).toEqual([{ custom_themes: [], theme_mode: "v1-dark" }]);
  });

  it("leaves theme_mode alone when the deleted theme is not active", async () => {
    withConfig({ custom_themes: [existing], theme_mode: "v1-light" });

    await appearanceHandlers["theme.custom-delete"]({ id: "c1" });

    expect(savedConfigs()).toEqual([{ custom_themes: [] }]);
  });

  it("refuses an unknown theme id", async () => {
    await expect(appearanceHandlers["theme.custom-delete"]({ id: "nope" })).rejects.toMatchObject({
      name: "unknown_theme",
    });
    expect(savedConfigs()).toEqual([]);
  });
});

describe("custom theme refusal reasons", () => {
  it("lists unknown_font and unknown_theme in frontend-reasons.json", () => {
    expect(reasons).toContain("unknown_font");
    expect(reasons).toContain("unknown_theme");
  });
});
