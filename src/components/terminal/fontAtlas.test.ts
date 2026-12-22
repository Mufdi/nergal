import { describe, expect, it } from "vitest";
import { atlasKey, slotWidthPx } from "./fontAtlas";

describe("atlasKey", () => {
  it("separates the glyph of a wide cell from the same character at width 1", () => {
    expect(atlasKey("中", "#fff", false, false, 2)).not.toBe(atlasKey("中", "#fff", false, false, 1));
  });
});

describe("slotWidthPx", () => {
  it("scales the copy width with the span", () => {
    expect(slotWidthPx(2, 8)).toBe(16);
    expect(slotWidthPx(1, 8)).toBe(8);
  });
});
