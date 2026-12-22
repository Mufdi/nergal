import { describe, expect, it } from "vitest";
import { besideDockSide, requestCardSideClass } from "./besideDock";
import { toasterPosition } from "./toasterPosition";

describe("besideDock", () => {
  it("Worktree and resume requests stay visible beside the dock", () => {
    expect(besideDockSide(1)).toBe("left");
    expect(besideDockSide(2)).toBe("left");
    expect(besideDockSide(0)).toBe("right");
    expect(requestCardSideClass(1)).toBe("left-3");
    expect(requestCardSideClass(0)).toBe("right-3");
  });

  it("Toasts stay visible beside the dock", () => {
    for (const n of [0, 1, 3]) {
      expect(toasterPosition(n)).toBe(`bottom-${besideDockSide(n)}`);
    }
  });
});
