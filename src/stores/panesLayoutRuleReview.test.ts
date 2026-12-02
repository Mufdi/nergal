import { describe, expect, it } from "vitest";
import { shouldApplyPreset } from "./panesLayoutRule";

describe("shouldApplyPreset with a session change and a preset change together", () => {
  it("keeps the widths when the focused pane changes with two panes", () => {
    expect(shouldApplyPreset({ sessionChanged: true, presetChanged: true, paneCount: 2 })).toBe(false);
    expect(shouldApplyPreset({ sessionChanged: true, presetChanged: true, paneCount: 3 })).toBe(false);
  });

  it("applies both changes together with one pane", () => {
    expect(shouldApplyPreset({ sessionChanged: true, presetChanged: true, paneCount: 1 })).toBe(true);
  });

  it("still applies a preset change inside the same session with two panes", () => {
    expect(shouldApplyPreset({ sessionChanged: false, presetChanged: true, paneCount: 2 })).toBe(true);
  });
});
