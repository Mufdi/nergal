import { atom, type Getter, type Setter } from "jotai";
import {
  closePane,
  closeShellPane,
  collapseCarry,
  focusPaneAt,
  MIN_PANE_COLS,
  neighborPaneIndex,
  openPaneBeside,
  openShellPaneBeside,
  paneIndexOf,
  removedShellIds,
  removeSessions,
  reopenPaneAt,
  setPaneSizes,
  type OpenPaneResult,
  type PaneDir,
  type PaneLayout,
} from "@/lib/paneLayout";
import { parseFreeShellKey } from "@/lib/shellPane";
import { disposeShells } from "./shellDisposal";
import { NO_SESSION_PANEL_KEY, PANES_PANEL_KEY, rightPanelCollapsedMapAtom } from "./panelCollapse";
import { toastsAtom } from "./toast";
import { activeSessionIdAtom, paneLayoutAtom } from "./workspace";

/// The collapse carry rides in the same write as the layout so no commit sees
/// a collapse key that points at a stale slot.
function commitLayout(get: Getter, set: Setter, next: PaneLayout) {
  const prev = get(paneLayoutAtom);
  if (next === prev) return;
  const carry = collapseCarry(prev, next, get(rightPanelCollapsedMapAtom), {
    panes: PANES_PANEL_KEY,
    noSession: NO_SESSION_PANEL_KEY,
  });
  if (carry) set(rightPanelCollapsedMapAtom, { ...get(rightPanelCollapsedMapAtom), ...carry });
  set(paneLayoutAtom, next);
  disposeShells(removedShellIds(prev, next));
}

function noRoomToast(set: Setter) {
  set(toastsAtom, {
    message: "No room for another pane",
    description: `Each pane needs at least ${MIN_PANE_COLS} columns. Close a pane or widen the window.`,
    type: "info",
  });
}

export const openInNewPaneAction = atom(
  null,
  (get, set, args: { sessionId: string; capacity: number }): OpenPaneResult => {
    const { layout, result } = openPaneBeside(get(paneLayoutAtom), args.sessionId, args.capacity);
    if (result === "no-room") {
      noRoomToast(set);
      return result;
    }
    commitLayout(get, set, layout);
    return result;
  },
);

export const replaceFocusedPaneAction = atom(null, (_get, set, sessionId: string) => {
  set(activeSessionIdAtom, sessionId);
});

export const closePaneAction = atom(null, (get, set, index: number) => {
  commitLayout(get, set, closePane(get(paneLayoutAtom), index));
});

export const closeFocusedPaneAction = atom(null, (get, set) => {
  commitLayout(get, set, closePane(get(paneLayoutAtom), get(paneLayoutAtom).focusedIndex));
});

export const focusPaneAction = atom(null, (get, set, index: number) => {
  commitLayout(get, set, focusPaneAt(get(paneLayoutAtom), index));
});

export const focusPaneByKeyAction = atom(null, (get, set, key: string) => {
  const layout = get(paneLayoutAtom);
  const shellId = parseFreeShellKey(key);
  const index =
    shellId === null ? paneIndexOf(layout, key) : layout.panes.findIndex((p) => p.shellId === shellId);
  if (index >= 0) commitLayout(get, set, focusPaneAt(layout, index));
});

export const focusPaneBySessionAction = focusPaneByKeyAction;

export const focusNeighborPaneAction = atom(null, (get, set, dir: PaneDir): boolean => {
  const layout = get(paneLayoutAtom);
  const index = neighborPaneIndex(layout, dir);
  if (index === null) return false;
  commitLayout(get, set, focusPaneAt(layout, index));
  return true;
});

export const removeSessionsFromPanesAction = atom(
  null,
  (get, set, sessionIds: string[]): boolean => {
    const { layout, closedPane } = removeSessions(get(paneLayoutAtom), sessionIds);
    commitLayout(get, set, layout);
    return closedPane;
  },
);

export const reopenPaneAction = atom(
  null,
  (get, set, args: { sessionId: string; index: number; focus: boolean }) => {
    commitLayout(get, set, reopenPaneAt(get(paneLayoutAtom), args.sessionId, args.index, args.focus));
  },
);

export const setPaneSizesAction = atom(null, (get, set, sizes: Record<string, number>) => {
  commitLayout(get, set, setPaneSizes(get(paneLayoutAtom), sizes));
});

export const replaceLayoutAction = atom(null, (get, set, next: PaneLayout) => commitLayout(get, set, next));

export const openShellPaneAction = atom(
  null,
  (get, set, args: { shellId: string; capacity: number }): "opened" | "no-room" => {
    const { layout, result } = openShellPaneBeside(get(paneLayoutAtom), args.shellId, args.capacity);
    if (result === "no-room") {
      noRoomToast(set);
      return result;
    }
    commitLayout(get, set, layout);
    return result;
  },
);

export const closeShellPaneAction = atom(null, (get, set, shellId: string) => {
  commitLayout(get, set, closeShellPane(get(paneLayoutAtom), shellId));
});
