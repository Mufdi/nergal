import { describe, expect, it } from "vitest";
import { isFindBarEvent } from "./findBarEvent";

function node(insideBar: boolean): EventTarget {
  return {
    closest: (selector: string) => (selector === "[data-terminal-find]" && insideBar ? {} : null),
  } as unknown as EventTarget;
}

describe("isFindBarEvent", () => {
  it("is true for a target inside the find bar host", () => {
    expect(isFindBarEvent(node(true))).toBe(true);
  });

  it("is false for the canvas, the textarea or any other target", () => {
    expect(isFindBarEvent(node(false))).toBe(false);
    expect(isFindBarEvent(null)).toBe(false);
    expect(isFindBarEvent({} as EventTarget)).toBe(false);
  });
});
