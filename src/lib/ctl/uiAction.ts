import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom, runAgentInitiated, shortcutRegistryAtom, type FocusZone } from "@/stores/shortcuts";
import { localhostPortsAtom } from "@/stores/browser";
import { worktreeRequestsAtom } from "@/stores/worktreeGate";
import { activeSessionIdAtom, paneCountAtom, paneLayoutAtom } from "@/stores/workspace";
import { neighborPaneIndex } from "@/lib/paneLayout";
import { refuse } from "./refuse";

const ZONES: readonly FocusZone[] = ["terminal", "panel", "sidebar"];
const SWITCHES_SESSION_OUTSIDE_PANEL = new Set(["next-tab", "prev-tab"]);

function noEffectReason(id: string): string | null {
  switch (id) {
    case "toggle-ports":
      return appStore.get(localhostPortsAtom).length === 0 ? "no dev server port is open" : null;
    case "close-pane":
      return appStore.get(paneCountAtom) < 2 ? "only one pane is open" : null;
    case "focus-pane-left":
      return neighborPaneIndex(appStore.get(paneLayoutAtom), -1) === null ? "no pane to the left" : null;
    case "focus-pane-right":
      return neighborPaneIndex(appStore.get(paneLayoutAtom), 1) === null ? "no pane to the right" : null;
    case "focus-worktree-gate":
      return appStore.get(worktreeRequestsAtom).length === 0 ? "no worktree request is waiting" : null;
    default:
      return null;
  }
}

export function runUiAction(args: Record<string, unknown>): unknown {
  const id = String(args.id);
  const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  if (!action) throw refuse("unknown_action", `${id} is not a shortcut action`);
  if (args.session_id !== undefined && args.session_id !== appStore.get(activeSessionIdAtom)) {
    throw refuse("not_active", "that session is not the active one; run session.open first");
  }
  if (SWITCHES_SESSION_OUTSIDE_PANEL.has(id) && args.zone !== "panel") {
    throw refuse(
      "zone_required",
      `${id} switches the active session unless zone=panel; pass zone=panel for the panel tabs or use session.open to switch a session`,
    );
  }
  const reason = noEffectReason(id);
  const previousZone = appStore.get(focusZoneAtom);
  const zone = ZONES.find((z) => z === args.zone);
  if (zone) appStore.set(focusZoneAtom, zone);
  try {
    runAgentInitiated(() => action.handler());
  } finally {
    appStore.set(focusZoneAtom, previousZone);
  }
  return reason ? { id, ran: true, effect: false, reason } : { id, ran: true, effect: true };
}
