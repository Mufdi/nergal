export interface PanelRef {
  isCollapsed(): boolean;
  collapse(): void;
  expand(): void;
}

export type PanelRequest = "open" | "collapsed";

export function applyPanelRequest(_panel: PanelRef | null, _request: PanelRequest): boolean {
  throw new Error("not implemented");
}
