import { describe, expect, it } from "vitest";
import { isOnScreen } from "./paneVisibility";

const visibleCenter = {
  regionHidden: false,
  displayed: true,
  region: "center" as const,
  isActiveQuakeKey: false,
  assignedToPane: true,
};

describe("isOnScreen", () => {
  it("counts a displayed center entry assigned to a pane, focused or not", () => {
    expect(isOnScreen(visibleCenter)).toBe(true);
  });

  it("does not count a center entry that no pane holds", () => {
    expect(isOnScreen({ ...visibleCenter, assignedToPane: false })).toBe(false);
  });

  it("counts a quake entry only as the active quake key", () => {
    const quake = { ...visibleCenter, region: "quake" as const, assignedToPane: false };
    expect(isOnScreen({ ...quake, isActiveQuakeKey: true })).toBe(true);
    expect(isOnScreen({ ...quake, isActiveQuakeKey: false })).toBe(false);
  });

  it("never counts an entry of a hidden region", () => {
    expect(isOnScreen({ ...visibleCenter, regionHidden: true })).toBe(false);
    expect(
      isOnScreen({ ...visibleCenter, region: "quake", isActiveQuakeKey: true, regionHidden: true }),
    ).toBe(false);
  });

  it("never counts a container that is not displayed", () => {
    expect(isOnScreen({ ...visibleCenter, displayed: false })).toBe(false);
  });
});
