import { describe, expect, it } from "vitest";
import {
  chordHintKeys,
  classifySidebarEntry,
  nextHintsArmed,
  sidebarHintMode,
  sidebarRowHints,
} from "./sidebarHints";

describe("sidebarRowHints", () => {
  it("lists the main row actions with their labels", () => {
    expect(sidebarRowHints()).toEqual([
      { keys: ["arrowup", "arrowdown"], label: "navigate" },
      { keys: ["enter"], label: "open" },
      { keys: ["ctrl+enter"], label: "open beside" },
      { keys: ["r"], label: "rename" },
      { keys: ["d"], label: "delete" },
      { keys: ["x"], label: "clear chats" },
    ]);
  });
});

describe("classifySidebarEntry", () => {
  it.each([
    ["a launch or mouse entry without a keyboard signal", "terminal", "sidebar", false, "none"],
    ["Alt+Left after an in-zone click", "terminal", "sidebar", true, "keyboard-entry"],
    ["leaving the sidebar", "sidebar", "terminal", false, "zone-left"],
  ])("%s", (_name, prevZone, nextZone, keyboardSignal, expected) => {
    expect(classifySidebarEntry({ prevZone, nextZone, keyboardSignal })).toBe(expected);
  });
});

describe("nextHintsArmed", () => {
  it("a keyboard entry arms the strip", () => {
    expect(nextHintsArmed(false, "keyboard-entry")).toBe(true);
    expect(sidebarHintMode(false, "sidebar", true, 240)).toBe("full");
  });

  it("an arrow key in the zone arms the strip", () => {
    expect(nextHintsArmed(false, "key-in-zone")).toBe(true);
  });

  it("leaving the zone disarms the strip", () => {
    expect(nextHintsArmed(true, "zone-left")).toBe(false);
    expect(sidebarHintMode(false, "terminal", true, 240)).toBe("hidden");
  });
});

describe("sidebarHintMode", () => {
  it("stays hidden while not armed", () => {
    expect(sidebarHintMode(false, "sidebar", false, 240)).toBe("hidden");
  });

  it("never shows in the collapsed rail", () => {
    expect(sidebarHintMode(true, "sidebar", true, 240)).toBe("hidden");
  });

  it.each([
    [200, "full"],
    [199, "keys"],
    [120, "keys"],
    [119, "hidden"],
  ])("width %i px gives %s", (width, expected) => {
    expect(sidebarHintMode(false, "sidebar", true, width)).toBe(expected);
  });
});

describe("chordHintKeys", () => {
  const defaults = [
    { id: "leader", keys: "ctrl+space" },
    { id: "clear-completed-tasks", keys: "leader t" },
  ];

  it("renders the default chord as leader plus t", () => {
    expect(chordHintKeys(defaults, "clear-completed-tasks")).toEqual(["ctrl+space", "t"]);
  });

  it("follows a rebound leader", () => {
    const registry = [{ id: "leader", keys: "ctrl+alt+k" }, defaults[1]];
    expect(chordHintKeys(registry, "clear-completed-tasks")).toEqual(["ctrl+alt+k", "t"]);
  });

  it("follows a rebound continuation", () => {
    const registry = [defaults[0], { id: "clear-completed-tasks", keys: "leader shift+t" }];
    const keys = chordHintKeys(registry, "clear-completed-tasks");
    expect(keys[keys.length - 1]).toBe("shift+t");
  });

  it("renders a non-chord binding as one chip", () => {
    const registry = [defaults[0], { id: "clear-completed-tasks", keys: "ctrl+shift+t" }];
    expect(chordHintKeys(registry, "clear-completed-tasks")).toEqual(["ctrl+shift+t"]);
  });

  it.each([
    ["a missing entry", [defaults[0]]],
    ["an empty binding", [defaults[0], { id: "clear-completed-tasks", keys: "" }]],
  ])("renders nothing for %s", (_name, registry) => {
    expect(chordHintKeys(registry, "clear-completed-tasks")).toEqual([]);
  });
});
