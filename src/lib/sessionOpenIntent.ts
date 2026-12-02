export type SessionPlacement = "focused" | "beside";
export type CtrlEnterOwner = "field" | "sidebar" | "fullscreen";
export type SessionMenuItemId = "open-beside" | "move-to-tab" | "rename" | "delete" | "close-tab";

export const SIDEBAR_SELECTED_SESSION_SELECTOR = "";

export const MENU_LABELS: Record<SessionMenuItemId, string> = {
  "open-beside": "Open beside",
  "move-to-tab": "Move to tab",
  rename: "Rename",
  delete: "Delete",
  "close-tab": "Close tab",
};

interface ModifierState {
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

export function openPlacement(_mods: ModifierState): SessionPlacement {
  return "focused";
}

export function ctrlEnterOwner(_state: {
  inNonTerminalField: boolean;
  inSidebarZone: boolean;
  sidebarSessionSelected: boolean;
}): CtrlEnterOwner {
  return "fullscreen";
}

export function sessionMenuItems(_state: {
  surface: "sidebar" | "topbar";
  inPane: boolean;
  paneCount: number;
  completed: boolean;
  canDelete: boolean;
}): SessionMenuItemId[] {
  return [];
}
