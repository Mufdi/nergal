import { describe, expect, it } from "vitest";
import { MENU_LABELS, sessionMenuItems, sessionQuickAction } from "./sessionOpenIntent";

describe("sessionQuickAction: the hover button that replaces the Session actions menu trigger", () => {
  it("offers Open beside for a session in no pane", () => {
    expect(sessionQuickAction({ inPane: false, paneCount: 2, completed: false })).toEqual({
      id: "open-beside",
      label: "Open beside",
    });
  });

  it("offers Open beside when the layout holds a single pane the session is not in", () => {
    expect(sessionQuickAction({ inPane: false, paneCount: 1, completed: false })?.id).toBe("open-beside");
  });

  it("offers Move to tab for a session in one of two or more panes", () => {
    expect(sessionQuickAction({ inPane: true, paneCount: 2, completed: false })).toEqual({
      id: "move-to-tab",
      label: "Move to tab",
    });
    expect(sessionQuickAction({ inPane: true, paneCount: 3, completed: false })?.id).toBe("move-to-tab");
  });

  it("offers Move to tab to a completed session that still sits in a pane", () => {
    expect(sessionQuickAction({ inPane: true, paneCount: 2, completed: true })?.id).toBe("move-to-tab");
  });

  it("offers nothing for a completed session in no pane", () => {
    expect(sessionQuickAction({ inPane: false, paneCount: 2, completed: true })).toBeNull();
  });

  it("offers nothing for the only pane session, which cannot move to a tab", () => {
    expect(sessionQuickAction({ inPane: true, paneCount: 1, completed: false })).toBeNull();
  });

  it("uses the same labels as the context menu", () => {
    expect(sessionQuickAction({ inPane: false, paneCount: 1, completed: false })?.label).toBe(
      MENU_LABELS["open-beside"],
    );
    expect(sessionQuickAction({ inPane: true, paneCount: 2, completed: false })?.label).toBe(
      MENU_LABELS["move-to-tab"],
    );
  });

  const cases = [false, true].flatMap((inPane) =>
    [1, 2, 3].flatMap((paneCount) =>
      [false, true].map((completed) => ({ inPane, paneCount, completed })),
    ),
  );

  it.each(cases)("agrees with the sidebar context menu for %o", (state) => {
    const menuAction = sessionMenuItems({ surface: "sidebar", canDelete: true, ...state }).find(
      (id) => id === "open-beside" || id === "move-to-tab",
    );
    expect(sessionQuickAction(state)?.id ?? null).toBe(menuAction ?? null);
  });
});
