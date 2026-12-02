import { atom } from "jotai";
import { openPaneBeside, paneIndexOf, sessionPaneCount, MIN_PANE_COLS, type OpenPaneResult } from "@/lib/paneLayout";
import type { SessionPlacement } from "@/lib/sessionOpenIntent";
import { closePaneAction, openInNewPaneAction, replaceFocusedPaneAction } from "./panes";
import { addSessionToWorkspace } from "./sessionActivation";
import { toastsAtom } from "./toast";
import { activeSessionIdAtom, paneLayoutAtom, type Session } from "./workspace";

export const openSessionAction = atom(
  null,
  (
    _get,
    set,
    args: { sessionId: string; placement: SessionPlacement; capacity: number },
  ): OpenPaneResult | "replaced" => {
    if (args.placement === "focused") {
      set(replaceFocusedPaneAction, args.sessionId);
      return "replaced";
    }
    return set(openInNewPaneAction, { sessionId: args.sessionId, capacity: args.capacity });
  },
);

export const addAndPlaceSessionAction = atom(
  null,
  (get, set, args: { session: Session; placement: SessionPlacement; capacity: number }) => {
    const { session, placement, capacity } = args;
    addSessionToWorkspace(get, set, session);
    if (placement === "focused") {
      set(activeSessionIdAtom, session.id);
      return;
    }
    const { result } = openPaneBeside(get(paneLayoutAtom), session.id, capacity);
    if (result === "no-room") {
      set(activeSessionIdAtom, session.id);
      set(toastsAtom, {
        message: "No room for another pane",
        description: `Opened in the focused pane. Each pane needs at least ${MIN_PANE_COLS} columns.`,
        type: "info",
      });
      return;
    }
    set(openInNewPaneAction, { sessionId: session.id, capacity });
  },
);

export const moveSessionToTabAction = atom(null, (get, set, sessionId: string): boolean => {
  const layout = get(paneLayoutAtom);
  const index = paneIndexOf(layout, sessionId);
  if (index < 0 || sessionPaneCount(layout) < 2) return false;
  set(closePaneAction, index);
  return true;
});
