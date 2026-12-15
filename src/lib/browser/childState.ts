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

export function computeChildState(_input: ChildStateInput): ChildState {
  throw new Error("not implemented");
}

export function pickSlotRect(_elements: SlotCandidate[]): Rect | null {
  throw new Error("not implemented");
}
