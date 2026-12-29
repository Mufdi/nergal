// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { nextNavKey, scrollTextFirst } from "./detailNavCursor";

const keys = ["copyid", "open", "status", "sub:a"];

describe("nextNavKey", () => {
  it("starts at the first key from no cursor, in either direction", () => {
    expect(nextNavKey(keys, null, "down")).toBe("copyid");
    expect(nextNavKey(keys, null, "up")).toBe("copyid");
  });

  it("moves down and up one key at a time", () => {
    expect(nextNavKey(keys, "open", "down")).toBe("status");
    expect(nextNavKey(keys, "status", "up")).toBe("open");
  });

  it("clamps at both ends", () => {
    expect(nextNavKey(keys, "sub:a", "down")).toBe("sub:a");
    expect(nextNavKey(keys, "copyid", "up")).toBe("copyid");
  });

  it("falls back to the first key when the cursor is no longer visible", () => {
    expect(nextNavKey(keys, "gone", "down")).toBe("copyid");
    expect(nextNavKey(keys, "gone", "up")).toBe("copyid");
  });

  it("returns null when there is nothing to navigate", () => {
    expect(nextNavKey([], null, "down")).toBeNull();
    expect(nextNavKey([], "open", "up")).toBeNull();
  });
});

function box(top: number, bottom: number): DOMRect {
  return { top, bottom } as DOMRect;
}

/// A text area of 200 px that shows 100 px, with one action at 150 px.
function world(scrollTop: number) {
  const scroller = document.createElement("div");
  const action = document.createElement("button");
  const outside = document.createElement("button");
  scroller.append(action);
  Object.defineProperties(scroller, { clientHeight: { value: 100 }, scrollHeight: { value: 200 } });
  scroller.scrollTop = scrollTop;
  scroller.scrollBy = ((_x: number, y: number) => {
    scroller.scrollTop = Math.min(100, Math.max(0, scroller.scrollTop + y));
  }) as typeof scroller.scrollBy;
  scroller.getBoundingClientRect = () => box(0, 100);
  action.getBoundingClientRect = () => box(150 - scroller.scrollTop, 170 - scroller.scrollTop);
  return { scroller, action, outside };
}

describe("scrollTextFirst", () => {
  it("scrolls down until the next action shows, then lets the cursor move", () => {
    const { scroller, action } = world(0);
    expect(scrollTextFirst(scroller, action, "down")).toBe(true);
    expect(scroller.scrollTop).toBe(48);
    expect(scrollTextFirst(scroller, action, "down")).toBe(true);
    expect(scrollTextFirst(scroller, action, "down")).toBe(false);
    expect(scroller.scrollTop).toBe(96);
  });

  it("scrolls the rest of the text after the last action", () => {
    const { scroller } = world(96);
    expect(scrollTextFirst(scroller, null, "down")).toBe(true);
    expect(scrollTextFirst(scroller, null, "down")).toBe(false);
  });

  it("moves down to an action outside the text without scrolling", () => {
    const { scroller, outside } = world(0);
    expect(scrollTextFirst(scroller, outside, "down")).toBe(false);
    expect(scroller.scrollTop).toBe(0);
  });

  it("scrolls up to the start before it leaves the text", () => {
    const { scroller, outside } = world(48);
    expect(scrollTextFirst(scroller, outside, "up")).toBe(true);
    expect(scrollTextFirst(scroller, outside, "up")).toBe(false);
  });

  it("moves up to an action that shows, and never scrolls without a text area", () => {
    const { scroller, action } = world(100);
    expect(scrollTextFirst(scroller, action, "up")).toBe(false);
    expect(scrollTextFirst(null, action, "down")).toBe(false);
  });
});
