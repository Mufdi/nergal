export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ChildStateInput {
  panelShown: boolean;
  isActiveTab: boolean;
  isActiveSession: boolean;
  slot: Rect | null;
  overlayRects: Rect[];
  appWindow: { w: number; h: number };
}

export interface ChildState {
  visible: boolean;
  rect: Rect | null;
}

export interface SlotCandidate {
  hasAttribute(name: string): boolean;
  getBoundingClientRect(): { x: number; y: number; width: number; height: number };
}

export function computeChildState(input: ChildStateInput): ChildState {
  const { slot, overlayRects } = input;
  const eligible = input.panelShown && input.isActiveTab && input.isActiveSession;
  const hasArea = slot != null && slot.w > 0 && slot.h > 0;
  const covered = hasArea && overlayRects.some((rect) => rectsOverlap(rect, slot));
  return { visible: eligible && hasArea && !covered, rect: slot };
}

function rectsOverlap(a: Rect, b: Rect): boolean {
  return a.w > 0 && a.h > 0 && a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

export const SLOT_ATTR = "data-browser-webview-slot";

export function pickSlotRect(elements: SlotCandidate[]): Rect | null {
  const slot = elements.find((el) => el.hasAttribute(SLOT_ATTR));
  if (!slot) return null;
  const r = slot.getBoundingClientRect();
  return { x: r.x, y: r.y, w: r.width, h: r.height };
}
