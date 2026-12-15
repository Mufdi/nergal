import type { Rect } from "./childState";

export interface OverlayCandidate {
  selector: string;
  rect: Rect;
  insideSlot: boolean;
  floatingPanelId: string | null;
}

export const OVERLAY_SELECTORS: string[] = [];

export function rectsIntersect(_a: Rect, _b: Rect): boolean {
  throw new Error("not implemented");
}

export function blockingOverlays(_candidates: OverlayCandidate[], _slot: Rect): OverlayCandidate[] {
  throw new Error("not implemented");
}
