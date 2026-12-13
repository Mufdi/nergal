import { describe, it, expect } from "vitest";
import { VISIBLE_THEMES } from "@/lib/themes";
import type { CustomTheme } from "@/lib/types";
import { themeList, themeSetPlan } from "@/lib/ctl/themeHandlers";

const custom: CustomTheme = {
  id: "custom-abc",
  label: "Mine",
  base_id: "v1-dark",
  primary: "#ff00aa",
  fonts: { interface: "a", terminal: "b", markdown: "c" },
};

describe("themeSetPlan", () => {
  it("Unknown theme", () => {
    expect(themeSetPlan("neon-pink", [custom])).toEqual({ error: "unknown_theme" });
  });

  it("Set a theme (a hidden built-in stays selectable)", () => {
    expect(themeSetPlan("v1-light", [])).toEqual({ theme_mode: "v1-light" });
  });

  it("accepts a custom theme id", () => {
    expect(themeSetPlan("custom-abc", [custom])).toEqual({ theme_mode: "custom-abc" });
  });
});

describe("themeList", () => {
  it("holds every visible built-in and every custom theme", () => {
    const result = themeList("v1-dark", [custom]);
    expect(result.current).toBe("v1-dark");
    const ids = result.themes.map((t) => t.id);
    for (const t of VISIBLE_THEMES) {
      expect(ids).toContain(t.id);
      expect(result.themes.find((x) => x.id === t.id)).toEqual({ id: t.id, label: t.label, custom: false });
    }
    expect(result.themes.find((x) => x.id === "custom-abc")).toEqual({
      id: "custom-abc",
      label: "Mine",
      custom: true,
    });
    expect(result.themes).toHaveLength(VISIBLE_THEMES.length + 1);
  });
});
