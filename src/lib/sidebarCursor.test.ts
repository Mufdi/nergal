import { describe, expect, it } from "vitest";
import { nextSidebarCursor } from "./sidebarCursor";

describe("nextSidebarCursor", () => {
  it("moves down from the marked item", () => {
    expect(nextSidebarCursor([false, true, false], "down")).toBe(2);
  });

  it("moves up from the marked item", () => {
    expect(nextSidebarCursor([false, true, false], "up")).toBe(0);
  });

  it("starts at the first item going down with no mark", () => {
    expect(nextSidebarCursor([false, false, false], "down")).toBe(0);
  });

  it("starts at the last item going up with no mark", () => {
    expect(nextSidebarCursor([false, false, false], "up")).toBe(2);
  });

  it("clamps at both ends like the arrow keys", () => {
    expect(nextSidebarCursor([false, false, true], "down")).toBe(2);
    expect(nextSidebarCursor([true, false, false], "up")).toBe(0);
  });

  it("returns -1 for an empty list", () => {
    expect(nextSidebarCursor([], "down")).toBe(-1);
  });
});
