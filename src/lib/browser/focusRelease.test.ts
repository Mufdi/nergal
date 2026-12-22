import { describe, expect, it } from "vitest";
import { shouldReleasePageFocus } from "./focusRelease";

describe("shouldReleasePageFocus", () => {
  it("releases when the zone moves away from the browser panel", () => {
    expect(shouldReleasePageFocus("panel", "terminal")).toBe(true);
    expect(shouldReleasePageFocus("panel", "quake")).toBe(true);
    expect(shouldReleasePageFocus("panel", "sidebar")).toBe(true);
  });

  it("releases when another zone takes focus", () => {
    expect(shouldReleasePageFocus("terminal", "sidebar")).toBe(true);
  });

  it("does not release while the zone stays the browser panel", () => {
    expect(shouldReleasePageFocus("panel", "panel")).toBe(false);
  });

  it("does not release when focus enters the browser panel", () => {
    expect(shouldReleasePageFocus("terminal", "panel")).toBe(false);
  });
});
