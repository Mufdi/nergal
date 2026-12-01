import { NO_SESSION_PANEL_KEY, PANES_PANEL_KEY } from "./panelCollapse";

export function panesCollapseKey(paneCount: number, activeSessionId: string | null): string {
  if (paneCount >= 2) return PANES_PANEL_KEY;
  return activeSessionId ?? NO_SESSION_PANEL_KEY;
}

export function shouldApplyPreset(args: {
  sessionChanged: boolean;
  presetChanged: boolean;
  paneCount: number;
}): boolean {
  if (args.presetChanged) return true;
  return args.sessionChanged && args.paneCount < 2;
}

export function planReviewMayOpen(
  rightCollapsedMap: Record<string, boolean>,
  collapseKey: string,
): boolean {
  return rightCollapsedMap[collapseKey] !== true;
}
