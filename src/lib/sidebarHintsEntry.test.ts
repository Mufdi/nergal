import { describe, expect, it } from "vitest";
import { chordHintKeys, classifySidebarEntry, hintWidthBand, nextHintsArmed } from "./sidebarHints";

describe("keyboard jump to a workspace", () => {
  it("arms the strip when the jump enters the sidebar from the terminal", () => {
    const entry = classifySidebarEntry({
      prevZone: "terminal",
      nextZone: "sidebar",
      keyboardSignal: true,
    });
    expect(entry).toBe("keyboard-entry");
    expect(nextHintsArmed(false, "keyboard-entry")).toBe(true);
  });
});

describe("hintWidthBand", () => {
  it.each([
    [200, "full"],
    [120, "keys"],
    [119, "hidden"],
  ])("width %i px gives %s", (width, expected) => {
    expect(hintWidthBand(width)).toBe(expected);
  });
});

describe("chordHintKeys with an empty leader", () => {
  it("shows no chips", () => {
    const registry = [
      { id: "leader", keys: "" },
      { id: "clear-completed-tasks", keys: "leader t" },
    ];
    expect(chordHintKeys(registry, "clear-completed-tasks")).toEqual([]);
  });
});
