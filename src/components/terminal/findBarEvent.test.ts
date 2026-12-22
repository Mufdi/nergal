import { describe, expect, it } from "vitest";
import { findBarKeyAction, isFindBarEvent } from "./findBarEvent";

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

describe("findBarKeyAction target", () => {
  it("Enter on a focused button activates it", () => {
    expect(findBarKeyAction({ code: "Enter", shiftKey: false }, false)).toBeNull();
    expect(findBarKeyAction({ code: "NumpadEnter", shiftKey: false }, false)).toBeNull();
  });

  it("Shift+Enter on a focused button activates it", () => {
    expect(findBarKeyAction({ code: "Enter", shiftKey: true }, false)).toBeNull();
  });

  it("Enter pressed while an input method is composing SHALL NOT navigate", () => {
    expect(findBarKeyAction({ code: "Enter", shiftKey: false, isComposing: true }, true)).toBeNull();
  });

  it("Escape closes the bar from a button", () => {
    expect(findBarKeyAction({ code: "Escape", shiftKey: false }, false)).toBe("close");
  });
});

describe("keys inside the bar", () => {
  it("Keys stay in the bar", () => {
    expect(isFindBarEvent(node(true))).toBe(true);
    expect(findBarKeyAction({ code: "KeyL", shiftKey: false }, true)).toBeNull();
    expect(findBarKeyAction({ code: "KeyS", shiftKey: false }, true)).toBeNull();
    expect(findBarKeyAction({ code: "Tab", shiftKey: false }, true)).toBe("cycle");
  });

  it("Tab stays in the bar", () => {
    expect(isFindBarEvent(node(true))).toBe(true);
    expect(findBarKeyAction({ code: "Tab", shiftKey: false }, false)).toBe("cycle");
    expect(findBarKeyAction({ code: "Tab", shiftKey: true }, true)).toBe("cycle");
  });
});
