import type { Rect } from "./childState";
import { BROWSER_FLOATING_PANEL_ID } from "./floatingPanelId";

export interface OverlayCandidate {
  selector: string;
  rect: Rect;
  insideSlot: boolean;
  floatingPanelId: string | null;
}

export const OVERLAY_SELECTORS: string[] = [
  '[role="dialog"]',
  '[role="alertdialog"]',
  '[role="menu"]',
  '[role="listbox"]',
  "[data-nergal-overlay]",
];

export function rectsIntersect(a: Rect, b: Rect): boolean {
  return a.w > 0 && a.h > 0 && b.w > 0 && b.h > 0
    && a.x < b.x + b.w && a.x + a.w > b.x
    && a.y < b.y + b.h && a.y + a.h > b.y;
}

export function blockingOverlays(candidates: OverlayCandidate[], slot: Rect): OverlayCandidate[] {
  return candidates.filter(
    (c) => !c.insideSlot && c.floatingPanelId !== BROWSER_FLOATING_PANEL_ID && rectsIntersect(c.rect, slot),
  );
}
