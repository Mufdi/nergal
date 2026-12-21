import { BROWSER_FLOATING_PANEL_ID } from "@/lib/browser/floatingPanelId";

export function floatingCardIsOverlay(panelId: string): boolean {
  return panelId !== BROWSER_FLOATING_PANEL_ID;
}
