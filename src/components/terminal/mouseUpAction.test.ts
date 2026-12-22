import { describe, expect, it } from "vitest";
import { mouseUpAction, suppressReleaseOnPress } from "./mouseUpAction";

describe("mouseUpAction", () => {
  it.each([
    { isDragging: false, isAltScreen: true, suppressRelease: true, expected: "none" },
    { isDragging: true, isAltScreen: true, suppressRelease: true, expected: "finish-drag" },
    { isDragging: true, isAltScreen: false, suppressRelease: false, expected: "finish-drag" },
    { isDragging: false, isAltScreen: true, suppressRelease: false, expected: "send-release" },
    { isDragging: false, isAltScreen: false, suppressRelease: false, expected: "none" },
  ])("returns $expected for %j", ({ expected, ...state }) => {
    expect(mouseUpAction(state)).toBe(expected);
  });
});

describe("triple click over a mouse-reporting TUI", () => {
  it("Triple click over a mouse-reporting TUI", () => {
    const afterThird = { isDragging: false, isAltScreen: true, suppressRelease: suppressReleaseOnPress(3) };
    expect(mouseUpAction(afterThird)).toBe("none");
    for (const detail of [1, 2]) {
      const ordinary = { isDragging: false, isAltScreen: true, suppressRelease: suppressReleaseOnPress(detail) };
      expect(mouseUpAction(ordinary)).toBe("send-release");
    }
  });
});

describe("suppressReleaseOnPress", () => {
  it("is set only by the third press and cleared by every other press", () => {
    expect(suppressReleaseOnPress(3)).toBe(true);
    for (const detail of [1, 2, 4]) {
      expect(suppressReleaseOnPress(detail)).toBe(false);
    }
  });
});
