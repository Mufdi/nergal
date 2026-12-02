import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

import { PRESET_SIZES } from "@/stores/layout";
import { defaultRightPanelSizes } from "./rightPanelWidth";

describe("defaultRightPanelSizes", () => {
  it("gives the right panel a third of the width left after the sidebar", () => {
    const { right, center } = defaultRightPanelSizes(15);
    expect(right).toBeCloseTo(85 / 3, 5);
    expect(center).toBeCloseTo((85 * 2) / 3, 5);
  });

  it("gives a third of the whole group when the sidebar is collapsed", () => {
    const { right, center } = defaultRightPanelSizes(0);
    expect(right).toBeCloseTo(100 / 3, 5);
    expect(center).toBeCloseTo(200 / 3, 5);
  });

  it("keeps sidebar, center and right adding up to the whole group", () => {
    for (const sidebar of [0, 6, 15, 22]) {
      const { right, center } = defaultRightPanelSizes(sidebar);
      expect(sidebar + center + right).toBeCloseTo(100, 5);
    }
  });

  it("keeps the panes at twice the right panel", () => {
    const { right, center } = defaultRightPanelSizes(18);
    expect(center / right).toBeCloseTo(2, 5);
  });
});

describe("PRESET_SIZES with a right panel", () => {
  it.each(["doc-review", "tool-workspace"] as const)("%s gives the right panel a third of the useful width", (preset) => {
    const sizes = PRESET_SIZES[preset];
    const expected = defaultRightPanelSizes(sizes.sidebar);
    expect(sizes.right).toBeCloseTo(expected.right, 5);
    expect(sizes.center).toBeCloseTo(expected.center, 5);
  });

  it("keeps terminal-focus without a right panel", () => {
    expect(PRESET_SIZES["terminal-focus"].right).toBe(0);
  });
});
