import { describe, expect, it } from "vitest";
import { ctrlEnterOwner, isCtrlEnterChord } from "./sessionOpenIntent";

const KEY = { ctrlKey: false, shiftKey: false, altKey: false, metaKey: false };

describe("isCtrlEnterChord", () => {
  it.each([
    ["Ctrl+Enter", { ...KEY, code: "Enter", ctrlKey: true }, true],
    ["Ctrl+NumpadEnter", { ...KEY, code: "NumpadEnter", ctrlKey: true }, true],
    ["a rebound F11", { ...KEY, code: "F11" }, false],
    ["a rebound Ctrl+Shift+Enter", { ...KEY, code: "Enter", ctrlKey: true, shiftKey: true }, false],
    ["Ctrl+Alt+Enter", { ...KEY, code: "Enter", ctrlKey: true, altKey: true }, false],
    ["Ctrl+Meta+Enter", { ...KEY, code: "Enter", ctrlKey: true, metaKey: true }, false],
    ["plain Enter", { ...KEY, code: "Enter" }, false],
    ["Ctrl+KeyK", { ...KEY, code: "KeyK", ctrlKey: true }, false],
  ] as const)("%s is %s", (_name, event, expected) => {
    expect(isCtrlEnterChord(event)).toBe(expected);
  });
});

describe("ctrlEnterOwner with the pressed key", () => {
  const sidebarRow = { inNonTerminalField: false, inSidebarZone: true, sidebarSessionSelected: true };

  it("a rebound fullscreen key in the sidebar still toggles fullscreen", () => {
    expect(ctrlEnterOwner({ ...sidebarRow, ctrlEnterPressed: false })).toBe("fullscreen");
  });

  it("Ctrl+Enter on a selected session row stays with the sidebar", () => {
    expect(ctrlEnterOwner({ ...sidebarRow, ctrlEnterPressed: true })).toBe("sidebar");
  });

  it("a text field keeps the key whatever was pressed", () => {
    expect(ctrlEnterOwner({ ...sidebarRow, inNonTerminalField: true, ctrlEnterPressed: false })).toBe("field");
  });
});
