export interface PanelRef {
  isCollapsed(): boolean;
  collapse(): void;
  expand(): void;
}

export type PanelRequest = "open" | "collapsed";

export function applyPanelRequest(panel: PanelRef | null, request: PanelRequest): boolean {
  if (!panel) return false;
  const collapsed = panel.isCollapsed();
  if (request === "collapsed" && !collapsed) {
    panel.collapse();
    return true;
  }
  if (request === "open" && collapsed) {
    panel.expand();
    return true;
  }
  return false;
}

export type PanelName = "sidebar" | "right";

let registered: Partial<Record<PanelName, PanelRef>> = {};

export function registerPanels(panels: Record<PanelName, PanelRef>): () => void {
  registered = panels;
  return () => {
    if (registered === panels) registered = {};
  };
}

export function requestPanel(name: PanelName, request: PanelRequest): boolean {
  return applyPanelRequest(registered[name] ?? null, request);
}
