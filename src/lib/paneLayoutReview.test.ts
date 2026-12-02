import { describe, expect, it } from "vitest";
import { setPaneSizes, type PaneLayout } from "./paneLayout";

const layout: PaneLayout = {
  panes: [
    { id: "pane-0", sessionId: "s1", size: 50 },
    { id: "pane-1", sessionId: "s2", size: 50 },
  ],
  focusedIndex: 0,
  nextPaneId: 2,
};

describe("setPaneSizes", () => {
  it("returns the same layout when every size already matches", () => {
    expect(setPaneSizes(layout, { "pane-0": 50, "pane-1": 50 })).toBe(layout);
  });

  it("returns a new layout when a size differs", () => {
    const next = setPaneSizes(layout, { "pane-0": 40, "pane-1": 60 });
    expect(next).not.toBe(layout);
    expect(next.panes.map((p) => p.size)).toEqual([40, 60]);
  });
});
