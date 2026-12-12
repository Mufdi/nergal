import { describe, expect, it } from "vitest";
import { blinkAllowed } from "./cursorBlink";

const ALL_OK = { focused: true, onScreen: true, cursorVisible: true, reducedMotion: false };

describe("blinkAllowed", () => {
  it("runs only when focused, on screen, with a visible cursor and no reduced motion", () => {
    expect(blinkAllowed(ALL_OK)).toBe(true);
  });

  it.each([
    ["an unfocused pane", { focused: false }],
    ["a pane off screen", { onScreen: false }],
    ["a hidden cursor", { cursorVisible: false }],
    ["reduced motion", { reducedMotion: true }],
  ])("does not run for %s", (_name, over) => {
    expect(blinkAllowed({ ...ALL_OK, ...over })).toBe(false);
  });
});
