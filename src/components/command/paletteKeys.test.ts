import { describe, expect, it, vi } from "vitest";
import { paletteEnterAction, paletteInputTakesFocus, paletteKeyAction } from "./paletteKeys";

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

describe("palette keys", () => {
  it("Palette opened by an agent ignores Enter", () => {
    expect(paletteKeyAction("Enter", false)).toBe("ignore");
    expect(paletteKeyAction("ArrowUp", false)).toBe("ignore");
    expect(paletteKeyAction("ArrowDown", false)).toBe("ignore");
  });

  it("Escape closes an unarmed palette without reaching the agent", () => {
    expect(paletteKeyAction("Escape", false)).toBe("close");
  });

  it("an armed palette maps each key to its action", () => {
    expect(paletteKeyAction("Escape", true)).toBe("close");
    expect(paletteKeyAction("ArrowDown", true)).toBe("down");
    expect(paletteKeyAction("ArrowUp", true)).toBe("up");
    expect(paletteKeyAction("Enter", true)).toBe("run");
    expect(paletteKeyAction("a", true)).toBe("ignore");
  });

  it("Arming the palette moves the focus to its input", () => {
    expect(paletteInputTakesFocus(true, false)).toBe(false);
    expect(paletteInputTakesFocus(true, true)).toBe(true);
    expect(paletteInputTakesFocus(false, true)).toBe(false);
  });
});
