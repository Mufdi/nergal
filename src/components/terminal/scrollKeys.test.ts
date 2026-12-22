import { describe, expect, it } from "vitest";
import { scrollIndicatorText, scrollSnapKey } from "./findBarEvent";

const key = (code: string, mods: Partial<{ shiftKey: boolean; ctrlKey: boolean; altKey: boolean; metaKey: boolean }> = {}) => ({
  code,
  shiftKey: false,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  ...mods,
});

describe("End while scrolled back returns to the live bottom", () => {
  it("plain End snaps when scrolled back", () => {
    expect(scrollSnapKey(key("End"), 12)).toBe(true);
  });
  it("Shift+End snaps at any offset", () => {
    expect(scrollSnapKey(key("End", { shiftKey: true }), 0)).toBe(true);
    expect(scrollSnapKey(key("End", { shiftKey: true }), 5)).toBe(true);
  });
  it("Escape snaps only while scrolled", () => {
    expect(scrollSnapKey(key("Escape"), 3)).toBe(true);
    expect(scrollSnapKey(key("Escape"), 0)).toBe(false);
  });
});

describe("End at the live bottom reaches the shell", () => {
  it("plain End at offset 0 is not swallowed", () => {
    expect(scrollSnapKey(key("End"), 0)).toBe(false);
  });
  it("Ctrl+End and other keys never snap", () => {
    expect(scrollSnapKey(key("End", { ctrlKey: true }), 9)).toBe(false);
    expect(scrollSnapKey(key("KeyA"), 9)).toBe(false);
  });
});

describe("The scroll indicator names the keys that work", () => {
  it("names End when the find bar is closed", () => {
    expect(scrollIndicatorText(false)).toBe("Scrolled — type or press End to return");
  });
  it("names Esc then End when the find bar is open", () => {
    expect(scrollIndicatorText(true)).toBe("Scrolled — Esc closes search, then End returns");
  });
});
