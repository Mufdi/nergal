import { describe, expect, it } from "vitest";
import {
  activateSession,
  closePane,
  closeShellPane,
  collapseCarry,
  cycleTabForFocusedPane,
  focusedPaneKey,
  focusedSessionId,
  focusedShellId,
  focusPaneAt,
  openPaneBeside,
  openShellPaneBeside,
  paneTabMarker,
  paneWalk,
  removedShellIds,
  removeSessions,
  reopenPaneAt,
  sessionPaneCount,
  shellIdsOf,
  type PaneLayout,
} from "./paneLayout";

type Spec = string | null;

function lay(specs: Spec[], focusedIndex: number, lastSessionPaneId?: string): PaneLayout {
  const out: PaneLayout = {
    panes: specs.map((spec, i) => {
      const base = { id: `pane-${i}`, size: 100 / specs.length };
      if (spec !== null && spec.startsWith("shell:")) {
        return { ...base, sessionId: null, shellId: spec.slice(6) };
      }
      return { ...base, sessionId: spec };
    }),
    focusedIndex,
    nextPaneId: specs.length,
  };
  if (lastSessionPaneId) out.lastSessionPaneId = lastSessionPaneId;
  return out;
}

const sessions = (l: PaneLayout) => l.panes.map((p) => p.sessionId);
const shells = (l: PaneLayout) => l.panes.map((p) => p.shellId ?? null);
const KEYS = { panes: "panes", noSession: "none" };

describe("shell pane in the model", () => {
  it("is not an empty pane and is not counted as a session pane", () => {
    const { layout, result } = openShellPaneBeside(lay(["s1"], 0), "x1", 3);

    expect(result).toBe("opened");
    expect(sessions(layout)).toEqual(["s1", null]);
    expect(shells(layout)).toEqual([null, "x1"]);
    expect(layout.focusedIndex).toBe(1);
    expect(sessionPaneCount(layout)).toBe(1);
  });

  it("opens beside the focused pane with equal sizes", () => {
    const { layout } = openShellPaneBeside(lay(["s1", "s2"], 0), "x1", 3);

    expect(shells(layout)).toEqual([null, "x1", null]);
    expect(layout.panes.map((p) => p.size)).toEqual([100 / 3, 100 / 3, 100 / 3]);
  });

  it("lets several shell panes coexist with different ids", () => {
    const first = openShellPaneBeside(lay(["s1"], 0), "x1", 3).layout;
    const second = openShellPaneBeside(first, "x2", 3).layout;

    expect(shells(second)).toEqual([null, "x1", "x2"]);
  });

  it("refuses the shell pane when there is no room", () => {
    const start = lay(["s1", "s2"], 0);
    const { layout, result } = openShellPaneBeside(start, "x1", 2);

    expect(result).toBe("no-room");
    expect(layout).toBe(start);
  });

  it("counts the shell pane toward the capacity", () => {
    const start = lay(["s1", "shell:x1"], 0);

    expect(openShellPaneBeside(start, "x2", 2).result).toBe("no-room");
  });

  it("keeps the last session pane when a shell opens from a session pane", () => {
    const { layout } = openShellPaneBeside(lay(["s1", "s2"], 1), "x1", 3);

    expect(layout.lastSessionPaneId).toBe("pane-1");
    expect(focusedSessionId(layout)).toBe("s2");
  });
});

describe("sessionPaneCount", () => {
  it("is 1 for a session and a shell", () => {
    expect(sessionPaneCount(lay(["s1", "shell:x1"], 0))).toBe(1);
  });

  it("is 2 for two sessions and a shell", () => {
    expect(sessionPaneCount(lay(["s1", "shell:x1", "s2"], 0))).toBe(2);
  });
});

describe("the right panel follows the last session pane", () => {
  it("keeps the last session when the shell pane takes focus", () => {
    const start = lay(["s1", "s2", "shell:x1"], 1);

    expect(focusedSessionId(focusPaneAt(start, 2))).toBe("s2");
  });

  it("falls back to the nearest session on the left when the last pane is gone", () => {
    const start = lay(["s1", "shell:x1", "s2"], 1, "pane-2");

    const next = closePane(start, 2);

    expect(sessions(next)).toEqual(["s1", null]);
    expect(focusedSessionId(next)).toBe("s1");
  });

  it("keeps the last session when an undo reopens a session without focus", () => {
    const start = lay(["s1", "shell:x1", "s2"], 1, "pane-2");

    const next = reopenPaneAt(start, "s3", 0, false);

    expect(sessions(next)).toEqual(["s3", "s1", null, "s2"]);
    expect(focusedSessionId(next)).toBe("s2");
    expect(next.lastSessionPaneId).toBe("pane-2");
  });

  it("keeps the last session pane across a removal beside a shell", () => {
    const start = lay(["s1", "shell:x1", "s2"], 1, "pane-2");

    const { layout } = removeSessions(start, ["s1"]);

    expect(focusedSessionId(layout)).toBe("s2");
    expect(layout.lastSessionPaneId).toBe("pane-2");
  });
});

describe("activateSession with a shell pane", () => {
  it("never replaces the shell pane with a session outside the panes", () => {
    const start = lay(["s1", "shell:x1"], 1, "pane-0");

    const next = activateSession(start, "s3");

    expect(sessions(next)).toEqual(["s3", null]);
    expect(shells(next)).toEqual([null, "x1"]);
    expect(next.focusedIndex).toBe(0);
  });

  it("focuses a session that is already in a pane", () => {
    const start = lay(["s1", "shell:x1", "s2"], 1);

    expect(activateSession(start, "s2").focusedIndex).toBe(2);
  });

  it("keeps the shell id on every branch", () => {
    const start = lay(["s1", "shell:x1", "s2"], 1, "pane-0");

    for (const id of ["s2", "s3", null]) {
      expect(shells(activateSession(start, id))).toEqual([null, "x1", null]);
    }
  });
});

describe("opening and reopening sessions beside a shell pane", () => {
  it("opens into the empty session pane beside a shell", () => {
    const { layout, result } = openPaneBeside(lay([null, "shell:x1"], 0), "s2", 3);

    expect(result).toBe("filled");
    expect(sessions(layout)).toEqual(["s2", null]);
    expect(shells(layout)).toEqual([null, "x1"]);
    expect(layout.focusedIndex).toBe(0);
  });

  it("focuses the filled pane when the shell was focused", () => {
    const { layout } = openPaneBeside(lay([null, "shell:x1"], 1), "s1", 3);

    expect(sessions(layout)).toEqual(["s1", null]);
    expect(layout.focusedIndex).toBe(0);
  });

  it("fills the empty session pane on undo and keeps the shell focused", () => {
    const next = reopenPaneAt(lay([null, "shell:x1"], 1), "s1", 0, false);

    expect(sessions(next)).toEqual(["s1", null]);
    expect(shells(next)).toEqual([null, "x1"]);
    expect(next.focusedIndex).toBe(1);
  });

  it("fills and focuses the empty session pane on a reopen with focus", () => {
    const next = reopenPaneAt(lay([null, "shell:x1"], 1), "s1", 0, true);

    expect(sessions(next)).toEqual(["s1", null]);
    expect(next.focusedIndex).toBe(0);
  });
});

describe("closing panes with a shell pane", () => {
  it("does not close the last session pane", () => {
    const start = lay(["s1", "shell:x1"], 0);

    expect(closePane(start, 0)).toBe(start);
  });

  it("does not close the last session pane while the shell is focused", () => {
    const start = lay(["s1", "shell:x1"], 1);

    expect(closePane(start, 0)).toBe(start);
  });

  it("closes a focused shell pane and focuses its left neighbor", () => {
    const next = closePane(lay(["s1", "s2", "shell:x1"], 2), 2);

    expect(sessions(next)).toEqual(["s1", "s2"]);
    expect(next.focusedIndex).toBe(1);
  });

  it("closes a shell pane by its shell id", () => {
    const next = closeShellPane(lay(["s1", "shell:x1", "s2"], 1), "x1");

    expect(sessions(next)).toEqual(["s1", "s2"]);
    expect(shellIdsOf(next)).toEqual([]);
  });
});

describe("removeSessions with a shell pane", () => {
  it("leaves an empty session pane when the only session is removed", () => {
    const { layout } = removeSessions(lay(["s1", "shell:x1"], 0), ["s1"]);

    expect(sessions(layout)).toEqual([null, null]);
    expect(shells(layout)).toEqual([null, "x1"]);
    expect(layout.focusedIndex).toBe(0);
  });

  it("moves focus to the kept empty pane when the focused pane is removed", () => {
    const { layout } = removeSessions(lay(["s1", "shell:x1", "s2"], 2), ["s1", "s2"]);

    expect(sessions(layout)).toEqual([null, null]);
    expect(shells(layout)).toEqual([null, "x1"]);
    expect(layout.focusedIndex).toBe(0);
  });

  it("keeps the focused shell pane focused", () => {
    const { layout } = removeSessions(lay(["s1", "shell:x1"], 1, "pane-0"), ["s1"]);

    expect(shells(layout)).toEqual([null, "x1"]);
    expect(layout.focusedIndex).toBe(1);
  });

  it("still returns a new pane id with no shell pane", () => {
    const start = lay(["s1", "s2"], 0);

    const { layout, closedPane } = removeSessions(start, ["s1", "s2"]);

    expect(closedPane).toBe(true);
    expect(layout.panes).toHaveLength(1);
    expect(layout.panes[0].id).toBe("pane-2");
  });
});

describe("start state helpers", () => {
  it("collapseCarry ignores a shell opening", () => {
    const prev = lay(["s1"], 0);
    const next = openShellPaneBeside(prev, "x1", 3).layout;

    expect(collapseCarry(prev, next, {}, KEYS)).toBeNull();
    expect(collapseCarry(lay(["s1", "s2"], 0), lay(["s1", "s2", "shell:x1"], 0), {}, KEYS)).toBeNull();
  });

  it("collapseCarry ignores a shell closing", () => {
    expect(collapseCarry(lay(["s1", "shell:x1"], 1), lay(["s1"], 0), {}, KEYS)).toBeNull();
  });
});

describe("Ctrl+Tab and the TopBar markers", () => {
  it("cycles the last session pane from a shell pane", () => {
    const start = lay(["s1", "shell:x1"], 1, "pane-0");
    const tab = cycleTabForFocusedPane(["s1", "s2", "s3"], start, 1);

    expect(tab).toBe("s2");
    const next = activateSession(start, tab);
    expect(sessions(next)).toEqual(["s2", null]);
    expect(next.focusedIndex).toBe(0);
  });

  it("shows no marker with one session pane", () => {
    expect(paneTabMarker("s1", lay(["s1", "shell:x1"], 0))).toBeNull();
  });

  it("counts session panes only for the markers", () => {
    const start = lay(["s1", "shell:x1", "s2"], 1, "pane-2");

    expect(paneTabMarker("s1", start)).toBe("other");
    expect(paneTabMarker("s2", start)).toBe("other");
  });
});

describe("paneWalk over a shell pane", () => {
  it("walks through the shell pane", () => {
    const start = lay(["s1", "shell:x1", "s2"], 0);

    expect(paneWalk(start, "terminal", 1)).toEqual({ kind: "pane", index: 1 });
    expect(paneWalk(lay(["s1", "shell:x1", "s2"], 1), "terminal", 1)).toEqual({
      kind: "pane",
      index: 2,
    });
  });
});

describe("shell keys and ids", () => {
  it("focusedPaneKey returns the free key for a focused shell pane", () => {
    expect(focusedPaneKey(lay(["s1", "shell:x1"], 1))).toBe("free::x1");
  });

  it("focusedPaneKey returns the session id for a session pane", () => {
    expect(focusedPaneKey(lay(["s1", "shell:x1"], 0))).toBe("s1");
  });

  it("focusedShellId returns the shell to close, or null", () => {
    expect(focusedShellId(lay(["s1", "shell:x1"], 1))).toBe("x1");
    expect(focusedShellId(lay(["s1", "shell:x1"], 0))).toBeNull();
  });

  it("lists the shell ids of a layout and the removed ones", () => {
    const prev = lay(["s1", "shell:x1", "shell:x2"], 0);
    const next = lay(["s1", "shell:x2"], 0);

    expect(shellIdsOf(prev)).toEqual(["x1", "x2"]);
    expect(removedShellIds(prev, next)).toEqual(["x1"]);
    expect(removedShellIds(next, next)).toEqual([]);
  });
});
