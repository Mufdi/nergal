import { beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({ sileo: sileoMock }));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import {
  closeFocusedPaneAction,
  closePaneAction,
  focusNeighborPaneAction,
  focusPaneAction,
  focusPaneBySessionAction,
  openInNewPaneAction,
  removeSessionsFromPanesAction,
  reopenPaneAction,
  replaceFocusedPaneAction,
  setPaneSizesAction,
} from "./panes";
import { PANES_PANEL_KEY, rightPanelCollapsedMapAtom } from "./panelCollapse";
import { activeSessionIdAtom, paneLayoutAtom } from "./workspace";

function layout(ids: (string | null)[], focusedIndex = 0, sizes?: number[]): PaneLayout {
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

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const focusedIndex = () => appStore.get(paneLayoutAtom).focusedIndex;

beforeEach(() => {
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(rightPanelCollapsedMapAtom, {});
});

describe("the active session follows the focused pane", () => {
  it("reads the session of the focused pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    expect(appStore.get(activeSessionIdAtom)).toBe("s2");
  });

  it("focuses the pane of a session that is in a pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(activeSessionIdAtom, "s2");
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("replaces the focused pane with a session outside the panes", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(activeSessionIdAtom, "s3");
    expect(sessionsOf()).toEqual(["s3", "s2"]);
    expect(focusedIndex()).toBe(0);
  });

  it("clears a single pane on null", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(activeSessionIdAtom, null);
    expect(sessionsOf()).toEqual([null]);
  });

  it("changes nothing on null with two panes", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(activeSessionIdAtom, null);
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("focuses the pane of a clicked TopBar tab", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(activeSessionIdAtom, "s2");
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("focuses the pane of a Ctrl+number session", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(activeSessionIdAtom, "s2");
    expect(focusedIndex()).toBe(1);
    expect(sessionsOf()).toEqual(["s1", "s2"]);
  });
});

describe("openInNewPaneAction", () => {
  it("opens beside the focused pane and makes the session active", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    const result = appStore.set(openInNewPaneAction, { sessionId: "s3", capacity: 3 });
    expect(result).toBe("opened");
    expect(sessionsOf()).toEqual(["s1", "s3", "s2"]);
    expect(focusedIndex()).toBe(1);
    expect(appStore.get(activeSessionIdAtom)).toBe("s3");
  });

  it("refuses with an info toast when the row has no room", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    const result = appStore.set(openInNewPaneAction, { sessionId: "s3", capacity: 2 });
    expect(result).toBe("no-room");
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(sileoMock.info).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "No room for another pane",
        description: "Each pane needs at least 60 columns. Close a pane or widen the window.",
      }),
    );
  });
});

describe("pane actions", () => {
  it("replaceFocusedPaneAction puts the session in the focused pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(replaceFocusedPaneAction, "s3");
    expect(sessionsOf()).toEqual(["s1", "s3"]);
  });

  it("closeFocusedPaneAction closes the focused pane and focuses its left neighbor", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 1));
    appStore.set(closeFocusedPaneAction);
    expect(sessionsOf()).toEqual(["s1", "s3"]);
    expect(focusedIndex()).toBe(0);
  });

  it("closePaneAction closes a pane that is not focused and resets sizes", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 2, [50, 25, 25]));
    appStore.set(closePaneAction, 0);
    expect(sessionsOf()).toEqual(["s2", "s3"]);
    expect(focusedIndex()).toBe(1);
    expect(appStore.get(paneLayoutAtom).panes.map((p) => p.size)).toEqual([50, 50]);
  });

  it("focusPaneAction focuses the pane at the index", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(focusPaneAction, 1);
    expect(focusedIndex()).toBe(1);
  });

  it("focusPaneBySessionAction focuses the pane of the session", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(focusPaneBySessionAction, "s2");
    expect(focusedIndex()).toBe(1);
  });

  it("focusPaneBySessionAction ignores a session in no pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(focusPaneBySessionAction, "s9");
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(0);
  });

  it("focusNeighborPaneAction moves focus and returns true", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 1));
    expect(appStore.set(focusNeighborPaneAction, 1)).toBe(true);
    expect(focusedIndex()).toBe(2);
  });

  it("focusNeighborPaneAction returns false at an edge and does not wrap", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    expect(appStore.set(focusNeighborPaneAction, 1)).toBe(false);
    expect(focusedIndex()).toBe(1);
  });

  it("reopenPaneAction reopens a pane at its old index with focus", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(reopenPaneAction, { sessionId: "s2", index: 1, focus: true });
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("setPaneSizesAction stores the sizes of a drag", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0, [50, 50]));
    appStore.set(setPaneSizesAction, { "pane-0": 70, "pane-1": 30 });
    expect(appStore.get(paneLayoutAtom).panes.map((p) => p.size)).toEqual([70, 30]);
  });

  it("removeSessionsFromPanesAction reports whether a pane closed", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    expect(appStore.set(removeSessionsFromPanesAction, ["s2"])).toBe(true);
    expect(sessionsOf()).toEqual(["s1"]);
    expect(appStore.set(removeSessionsFromPanesAction, ["s1"])).toBe(false);
    expect(sessionsOf()).toEqual([null]);
  });
});

describe("the panel collapse carry crosses 1 and 2 panes in the same update", () => {
  it("a new pane keeps the open panel", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(rightPanelCollapsedMapAtom, { s1: false });
    appStore.set(openInNewPaneAction, { sessionId: "s2", capacity: 3 });
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(appStore.get(rightPanelCollapsedMapAtom)[PANES_PANEL_KEY]).toBe(false);
  });

  it("going back to one pane keeps the panel state", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(rightPanelCollapsedMapAtom, { [PANES_PANEL_KEY]: false, s1: true });
    appStore.set(closeFocusedPaneAction);
    expect(sessionsOf()).toEqual(["s1"]);
    expect(appStore.get(rightPanelCollapsedMapAtom).s1).toBe(false);
  });

  it("carries through removeSessionsFromPanesAction", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(rightPanelCollapsedMapAtom, { [PANES_PANEL_KEY]: false, s1: true });
    appStore.set(removeSessionsFromPanesAction, ["s2"]);
    expect(sessionsOf()).toEqual(["s1"]);
    expect(appStore.get(rightPanelCollapsedMapAtom).s1).toBe(false);
  });

  it("carries through reopenPaneAction", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(rightPanelCollapsedMapAtom, { s1: false });
    appStore.set(reopenPaneAction, { sessionId: "s2", index: 1, focus: true });
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(appStore.get(rightPanelCollapsedMapAtom)[PANES_PANEL_KEY]).toBe(false);
  });

  it("does not touch the shared key between 2 and 3 panes", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(rightPanelCollapsedMapAtom, { [PANES_PANEL_KEY]: true });
    appStore.set(openInNewPaneAction, { sessionId: "s3", capacity: 3 });
    expect(sessionsOf()).toEqual(["s1", "s2", "s3"]);
    expect(appStore.get(rightPanelCollapsedMapAtom)).toEqual({ [PANES_PANEL_KEY]: true });
  });
});
