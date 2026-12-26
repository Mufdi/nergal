import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom, runAgentInitiated, shortcutRegistryAtom, type FocusZone } from "@/stores/shortcuts";
import { localhostPortsAtom } from "@/stores/browser";
import { activeSessionIdAtom, paneCountAtom, paneLayoutAtom } from "@/stores/workspace";
import { focusedShellId } from "@/lib/paneLayout";
import { isMarkdownTab } from "@/lib/markdownPreview";
import { activeTabAtom } from "@/stores/rightPanel";
import { panelTextScaleAtom, TEXT_SIZE_OPS, terminalFontSizeAtom } from "@/stores/textSize";
import { refuse } from "./refuse";

const ZONES: readonly FocusZone[] = ["terminal", "panel", "sidebar"];
const SWITCHES_SESSION_OUTSIDE_PANEL = new Set(["next-tab", "prev-tab"]);
const CLOSES_FOCUSED_PANE = new Set(["close-session", "close-pane"]);

function noEffectReason(id: string, zone: unknown): string | null {
  switch (id) {
    case "close-tab":
      return (zone ?? appStore.get(focusZoneAtom)) === "panel" && appStore.get(activeTabAtom)?.dirty
        ? "tab_dirty"
        : null;
    case "toggle-ports":
      return appStore.get(localhostPortsAtom).length === 0 ? "no dev server port is open" : null;
    case "toggle-markdown-preview":
      return isMarkdownTab(appStore.get(activeTabAtom)) ? null : "the active tab is not a markdown file";
    case "close-pane":
      return appStore.get(paneCountAtom) < 2 ? "only one pane is open" : null;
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
  const closesShell =
    (CLOSES_FOCUSED_PANE.has(id) || (id === "close-tab" && (args.zone ?? appStore.get(focusZoneAtom)) !== "panel")) &&
    focusedShellId(appStore.get(paneLayoutAtom)) !== null;
  if (closesShell) {
    throw refuse(
      "shell_pane",
      `${id} would close the focused shell pane, not what the dialog named; focus a session pane with pane.focus first`,
    );
  }
  const reason = noEffectReason(id, args.zone);
  const previousZone = appStore.get(focusZoneAtom);
  const zone = ZONES.find((z) => z === args.zone);
  if (zone) appStore.set(focusZoneAtom, zone);
  const textSizes = () => `${appStore.get(terminalFontSizeAtom)}/${appStore.get(panelTextScaleAtom)}`;
  const sizesBefore = TEXT_SIZE_OPS[id] ? textSizes() : null;
  try {
    runAgentInitiated(() => action.handler());
  } finally {
    appStore.set(focusZoneAtom, previousZone);
  }
  if (sizesBefore !== null && sizesBefore === textSizes()) {
    return { id, ran: true, effect: false, reason: "no text size changed" };
  }
  return reason ? { id, ran: true, effect: false, reason } : { id, ran: true, effect: true };
}
