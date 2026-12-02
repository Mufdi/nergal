import { describe, expect, it } from "vitest";
import {
  activateSession,
  clampedPaneMinPx,
  closePane,
  collapseCarry,
  cycleTabForFocusedPane,
  initialPaneLayout,
  maxPaneCount,
  neighborPaneIndex,
  nextTabForPane,
  openPaneBeside,
  paneMinWidthPx,
  paneTabMarker,
  paneWalk,
  reopenPaneAt,
  removeSessions,
  setPaneSizes,
  type PaneLayout,
} from "./paneLayout";

function layout(
  ids: (string | null)[],
  focusedIndex = 0,
  sizes?: number[],
): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({
      id: `pane-${i}`,
      sessionId,
      size: sizes?.[i] ?? 100 / ids.length,
    })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

const sessionsOf = (l: PaneLayout) => l.panes.map((p) => p.sessionId);
const sizesOf = (l: PaneLayout) => l.panes.map((p) => p.size);

describe("initial layout", () => {
  it("starts with one empty pane of size 100 focused", () => {
    const l = initialPaneLayout();
    expect(l.panes).toHaveLength(1);
    expect(l.panes[0].sessionId).toBeNull();
    expect(l.panes[0].size).toBe(100);
    expect(l.focusedIndex).toBe(0);
  });
});

describe("panes mix workspaces", () => {
  it("opens a session of another workspace beside the first", () => {
    const { layout: next } = openPaneBeside(layout(["a1"]), "b1", 3);
    expect(sessionsOf(next)).toEqual(["a1", "b1"]);
  });
});

describe("activateSession", () => {
  it("focuses the pane of a session that is in a pane", () => {
    const next = activateSession(layout(["s1", "s2"], 0), "s2");
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(1);
  });

  it("replaces the focused pane with a session outside the panes", () => {
    const next = activateSession(layout(["s1", "s2"], 0), "s3");
    expect(sessionsOf(next)).toEqual(["s3", "s2"]);
    expect(next.focusedIndex).toBe(0);
  });

  it("clears a single pane on null", () => {
    const next = activateSession(layout(["s1"]), null);
    expect(next.panes).toHaveLength(1);
    expect(next.panes[0].sessionId).toBeNull();
  });

  it("changes nothing on null with two panes", () => {
    const next = activateSession(layout(["s1", "s2"], 1), null);
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(1);
  });
});

describe("openPaneBeside", () => {
  it("opens beside the focused pane with equal sizes and focus", () => {
    const { layout: next, result } = openPaneBeside(layout(["s1", "s2"], 0), "s3", 3);
    expect(result).toBe("opened");
    expect(sessionsOf(next)).toEqual(["s1", "s3", "s2"]);
    expect(next.focusedIndex).toBe(1);
    for (const size of sizesOf(next)) expect(size).toBeCloseTo(100 / 3, 5);
    expect(new Set(next.panes.map((p) => p.id)).size).toBe(3);
  });

  it("focuses the pane of a session that is already in a pane", () => {
    const { layout: next, result } = openPaneBeside(layout(["s1", "s2"], 0), "s2", 3);
    expect(result).toBe("focused");
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(1);
  });

  it("fills the empty single pane", () => {
    const { layout: next, result } = openPaneBeside(layout([null]), "s1", 3);
    expect(result).toBe("filled");
    expect(sessionsOf(next)).toEqual(["s1"]);
    expect(sizesOf(next)).toEqual([100]);
  });

  it("refuses when the row has no room", () => {
    const { layout: next, result } = openPaneBeside(layout(["s1", "s2"], 0), "s3", 2);
    expect(result).toBe("no-room");
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(0);
  });
});

describe("closePane", () => {
  it("moves focus left when the focused middle pane closes", () => {
    const next = closePane(layout(["s1", "s2", "s3"], 1), 1);
    expect(sessionsOf(next)).toEqual(["s1", "s3"]);
    expect(next.focusedIndex).toBe(0);
  });

  it("keeps index 0 focused when the first pane closes", () => {
    const next = closePane(layout(["s1", "s2"], 0), 0);
    expect(sessionsOf(next)).toEqual(["s2"]);
    expect(next.focusedIndex).toBe(0);
  });

  it("keeps the focused session when another pane closes", () => {
    const next = closePane(layout(["s1", "s2", "s3"], 2), 0);
    expect(sessionsOf(next)).toEqual(["s2", "s3"]);
    expect(next.focusedIndex).toBe(1);
  });

  it("does not close the only pane", () => {
    const next = closePane(layout(["s1"]), 0);
    expect(sessionsOf(next)).toEqual(["s1"]);
  });

  it("resets the sizes to equal shares", () => {
    const next = closePane(layout(["s1", "s2", "s3"], 0, [50, 25, 25]), 2);
    expect(sizesOf(next)).toEqual([50, 50]);
  });
});

describe("setPaneSizes", () => {
  it("stores the sizes of a drag", () => {
    const next = setPaneSizes(layout(["s1", "s2"], 0, [50, 50]), { "pane-0": 70, "pane-1": 30 });
    expect(sizesOf(next)).toEqual([70, 30]);
  });

  it("ignores a call with other pane ids", () => {
    const next = setPaneSizes(layout(["s1", "s2"], 0, [50, 50]), { "pane-7": 70, "pane-8": 30 });
    expect(sizesOf(next)).toEqual([50, 50]);
  });
});

describe("removeSessions", () => {
  it("reports closedPane when a pane leaves a layout with 2 or more panes", () => {
    const { layout: next, closedPane } = removeSessions(layout(["s1", "s2", "s3"], 1), ["s2"]);
    expect(closedPane).toBe(true);
    expect(sessionsOf(next)).toEqual(["s1", "s3"]);
    expect(next.focusedIndex).toBe(0);
  });

  it("reports false for a session in no pane", () => {
    const { layout: next, closedPane } = removeSessions(layout(["s1", "s2"], 0), ["s9"]);
    expect(closedPane).toBe(false);
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
  });

  it("clears a single pane without reporting a closed pane", () => {
    const { layout: next, closedPane } = removeSessions(layout(["s1"]), ["s1"]);
    expect(closedPane).toBe(false);
    expect(sessionsOf(next)).toEqual([null]);
  });

  it("leaves one empty pane with a new id when every pane is removed", () => {
    const { layout: next } = removeSessions(layout(["s1", "s2"], 0), ["s1", "s2"]);
    expect(sessionsOf(next)).toEqual([null]);
    expect(sizesOf(next)).toEqual([100]);
    expect(["pane-0", "pane-1"]).not.toContain(next.panes[0].id);
  });
});

describe("reopenPaneAt", () => {
  it("reopens a pane at its old index with focus", () => {
    const next = reopenPaneAt(layout(["s1"]), "s2", 1, true);
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(1);
    expect(sizesOf(next)).toEqual([50, 50]);
  });

  it("only focuses a session that is already in a pane", () => {
    const next = reopenPaneAt(layout(["s1", "s2"], 0), "s2", 0, true);
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(1);
  });

  it("adds no pane for a session already in the only pane", () => {
    const next = reopenPaneAt(layout(["s2"]), "s2", 1, true);
    expect(sessionsOf(next)).toEqual(["s2"]);
  });

  it("keeps the focus when the session in a pane was not focused at close time", () => {
    const next = reopenPaneAt(layout(["s1", "s2"], 0), "s2", 1, false);
    expect(next.focusedIndex).toBe(0);
  });

  it("fills the single empty pane", () => {
    const next = reopenPaneAt(layout([null]), "s2", 1, true);
    expect(sessionsOf(next)).toEqual(["s2"]);
  });

  it("clamps the index to the pane count", () => {
    const next = reopenPaneAt(layout(["s1"]), "s2", 9, true);
    expect(sessionsOf(next)).toEqual(["s1", "s2"]);
  });
});

describe("neighborPaneIndex", () => {
  it("returns the neighbors in the middle", () => {
    const l = layout(["s1", "s2", "s3"], 1);
    expect(neighborPaneIndex(l, 1)).toBe(2);
    expect(neighborPaneIndex(l, -1)).toBe(0);
  });

  it("returns null at both edges", () => {
    expect(neighborPaneIndex(layout(["s1", "s2", "s3"], 0), -1)).toBeNull();
    expect(neighborPaneIndex(layout(["s1", "s2", "s3"], 2), 1)).toBeNull();
  });
});

describe("paneWalk", () => {
  it("walks to the next pane inside the terminal zone", () => {
    expect(paneWalk(layout(["s1", "s2", "s3"], 0), "terminal", 1)).toEqual({ kind: "pane", index: 1 });
  });

  it("leaves the zone at the last pane", () => {
    expect(paneWalk(layout(["s1", "s2"], 1), "terminal", 1)).toEqual({ kind: "zone" });
  });

  it("leaves the zone at the first pane", () => {
    expect(paneWalk(layout(["s1", "s2"], 0), "terminal", -1)).toEqual({ kind: "zone" });
  });

  it("cycles zones when entering the terminal zone", () => {
    expect(paneWalk(layout(["s1", "s2"], 1), "sidebar", 1)).toEqual({ kind: "zone" });
  });

  it("cycles zones as before with one pane", () => {
    expect(paneWalk(layout(["s1"]), "terminal", 1)).toEqual({ kind: "zone" });
  });
});

describe("cycleTabForFocusedPane", () => {
  const tabs = ["s1", "s2", "s3", "s4"];

  it("skips sessions in other panes going forward", () => {
    expect(cycleTabForFocusedPane(tabs, layout(["s1", "s2"], 0), 1)).toBe("s3");
    expect(cycleTabForFocusedPane(tabs, layout(["s3", "s2"], 0), 1)).toBe("s4");
  });

  it("skips sessions in other panes going back", () => {
    expect(cycleTabForFocusedPane(tabs, layout(["s3", "s2"], 0), -1)).toBe("s1");
  });

  it("wraps around the tabs", () => {
    expect(cycleTabForFocusedPane(tabs, layout(["s4", "s2"], 0), 1)).toBe("s1");
  });

  it("returns null when every tab is in a pane", () => {
    expect(cycleTabForFocusedPane(["s1", "s2"], layout(["s1", "s2"], 0), 1)).toBeNull();
  });
});

describe("pane room", () => {
  it("derives the minimum pane width from the cell width", () => {
    expect(paneMinWidthPx(8)).toBe(500);
  });

  it("fits 2 panes of 500 px in 1200 px but not 3", () => {
    expect(maxPaneCount(1200, 500)).toBe(2);
  });

  it("always has room for one pane", () => {
    expect(maxPaneCount(300, 500)).toBe(1);
  });

  it("squeezes the minimum to the fair share of a shrinking row", () => {
    expect(clampedPaneMinPx(1000, 3, 500)).toBe(328);
  });

  it("keeps the minimum while the row has room", () => {
    expect(clampedPaneMinPx(1600, 3, 500)).toBe(500);
  });
});

describe("nextTabForPane", () => {
  it("picks the next tab that is in no pane", () => {
    expect(nextTabForPane(["s1", "s2", "s3"], layout(["s1"]))).toBe("s2");
  });

  it("wraps around the tabs", () => {
    expect(nextTabForPane(["s1", "s2", "s3"], layout(["s3"]))).toBe("s1");
  });

  it("returns null when every tab is in a pane", () => {
    expect(nextTabForPane(["s1", "s2"], layout(["s1", "s2"]))).toBeNull();
  });
});

describe("paneTabMarker", () => {
  const two = layout(["s1", "s2"], 0);

  it("underlines the focused and the other pane tabs with two panes", () => {
    expect(paneTabMarker("s1", two)).toBe("focused");
    expect(paneTabMarker("s2", two)).toBe("other");
    expect(paneTabMarker("s3", two)).toBeNull();
  });

  it("marks nothing with one pane", () => {
    expect(paneTabMarker("s1", layout(["s1"]))).toBeNull();
  });
});

describe("collapseCarry", () => {
  const keys = { panes: "__panes__", noSession: "__no-session__" };

  it("seeds the shared key from the previously focused session on 1 to 2", () => {
    expect(collapseCarry(layout(["s1"]), layout(["s1", "s2"], 1), { s1: false }, keys)).toEqual({
      __panes__: false,
    });
  });

  it("seeds true when the previous key has no entry", () => {
    expect(collapseCarry(layout(["s1"]), layout(["s1", "s2"], 1), {}, keys)).toEqual({
      __panes__: true,
    });
  });

  it("writes the shared value to the remaining session on 2 to 1", () => {
    expect(
      collapseCarry(layout(["s1", "s2"], 1), layout(["s1"]), { __panes__: false, s1: true }, keys),
    ).toEqual({ s1: false });
  });

  it("returns null for 2 to 3 and for 1 to 1", () => {
    expect(collapseCarry(layout(["s1", "s2"]), layout(["s1", "s2", "s3"]), {}, keys)).toBeNull();
    expect(collapseCarry(layout(["s1"]), layout(["s2"]), {}, keys)).toBeNull();
  });
});
