import { describe, expect, it } from "vitest";
import {
  ctrlEnterOwner,
  openPlacement,
  SIDEBAR_SELECTED_SESSION_SELECTOR,
  sessionMenuItems,
} from "./sessionOpenIntent";

const NONE = { ctrlKey: false, shiftKey: false, altKey: false, metaKey: false };

describe("openPlacement", () => {
  it.each([
    ["no modifier", NONE, "focused"],
    ["Ctrl only", { ...NONE, ctrlKey: true }, "beside"],
    ["Ctrl+Shift", { ...NONE, ctrlKey: true, shiftKey: true }, "focused"],
    ["Ctrl+Alt", { ...NONE, ctrlKey: true, altKey: true }, "focused"],
    ["Ctrl+Meta", { ...NONE, ctrlKey: true, metaKey: true }, "focused"],
    ["Shift only", { ...NONE, shiftKey: true }, "focused"],
  ] as const)("%s gives %s", (_name, mods, expected) => {
    expect(openPlacement(mods)).toBe(expected);
  });
});

describe("ctrlEnterOwner", () => {
  it.each([
    ["a selected session row", { inNonTerminalField: false, inSidebarZone: true, sidebarSessionSelected: true }, "sidebar"],
    ["a workspace row", { inNonTerminalField: false, inSidebarZone: true, sidebarSessionSelected: false }, "fullscreen"],
    ["the terminal with a stale sidebar selection", { inNonTerminalField: false, inSidebarZone: false, sidebarSessionSelected: true }, "fullscreen"],
    ["a text field", { inNonTerminalField: true, inSidebarZone: true, sidebarSessionSelected: true }, "field"],
  ] as const)("%s", (_name, state, expected) => {
    expect(ctrlEnterOwner(state)).toBe(expected);
  });

  it("the sidebar selector targets the highlighted session row", () => {
    expect(SIDEBAR_SELECTED_SESSION_SELECTOR).toBe("[data-nav-selected='true'][data-session-id]");
  });
});

describe("sessionMenuItems", () => {
  const base = { surface: "sidebar", inPane: false, paneCount: 2, completed: false, canDelete: true } as const;

  it.each([
    ["a session in no pane", base, ["open-beside", "rename", "delete"]],
    ["a TopBar session in one of two panes", { ...base, surface: "topbar", inPane: true }, ["move-to-tab", "close-tab"]],
    ["the only pane session that cannot be deleted", { ...base, inPane: true, paneCount: 1, canDelete: false }, ["rename"]],
    ["a completed session", { ...base, completed: true }, ["rename", "delete"]],
    ["a sidebar session in one of two panes", { ...base, inPane: true }, ["move-to-tab", "rename", "delete"]],
    ["a TopBar session in no pane", { ...base, surface: "topbar" }, ["open-beside", "close-tab"]],
  ] as const)("menu of %s", (_name, state, expected) => {
    expect(sessionMenuItems(state)).toEqual(expected);
  });
});
