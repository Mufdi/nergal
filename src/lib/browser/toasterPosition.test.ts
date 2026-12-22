import { describe, expect, it } from "vitest";
import { toasterPosition } from "./toasterPosition";

describe("toasterPosition", () => {
  it("Toasts stay visible beside the dock", () => {
    expect(toasterPosition(1)).toBe("bottom-left");
    expect(toasterPosition(3)).toBe("bottom-left");
    expect(toasterPosition(0)).toBe("bottom-right");
  });
});
