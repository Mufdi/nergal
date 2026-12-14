import { describe, expect, it, vi } from "vitest";
import { paletteEnterAction } from "./paletteKeys";

describe("palette Enter", () => {
  it("does nothing while the palette is unarmed", () => {
    const run = vi.fn(() => "ran");
    expect(paletteEnterAction(false, run)).toBeUndefined();
    expect(run).not.toHaveBeenCalled();
  });

  it("runs the selected row once the user armed the palette", () => {
    const run = vi.fn(() => "ran");
    expect(paletteEnterAction(true, run)).toBe("ran");
    expect(run).toHaveBeenCalledOnce();
  });
});
