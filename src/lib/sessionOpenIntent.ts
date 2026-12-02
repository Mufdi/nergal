export type SessionPlacement = "focused" | "beside";
export type CtrlEnterOwner = "field" | "sidebar" | "fullscreen";
export type SessionMenuItemId = "open-beside" | "move-to-tab" | "rename" | "delete" | "close-tab";

export const SIDEBAR_SELECTED_SESSION_SELECTOR = "[data-nav-selected='true'][data-session-id]";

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

export function openPlacement(mods: ModifierState): SessionPlacement {
  return mods.ctrlKey && !mods.shiftKey && !mods.altKey && !mods.metaKey ? "beside" : "focused";
}

export function ctrlEnterOwner(state: {
  inNonTerminalField: boolean;
  inSidebarZone: boolean;
  sidebarSessionSelected: boolean;
  ctrlEnterPressed?: boolean;
}): CtrlEnterOwner {
  if (state.inNonTerminalField) return "field";
  if (state.inSidebarZone && state.sidebarSessionSelected && state.ctrlEnterPressed !== false) return "sidebar";
  return "fullscreen";
}

export function sessionMenuItems(state: {
  surface: "sidebar" | "topbar";
  inPane: boolean;
  paneCount: number;
  completed: boolean;
  canDelete: boolean;
}): SessionMenuItemId[] {
  const items: SessionMenuItemId[] = [];
  if (!state.inPane && !state.completed) items.push("open-beside");
  if (state.inPane && state.paneCount >= 2) items.push("move-to-tab");
  if (state.surface === "sidebar") {
    items.push("rename");
    if (state.canDelete) items.push("delete");
  } else {
    items.push("close-tab");
  }
  return items;
}

export interface SessionQuickAction {
  id: "open-beside" | "move-to-tab";
  label: string;
}

export function sessionQuickAction(state: {
  inPane: boolean;
  paneCount: number;
  completed: boolean;
}): SessionQuickAction | null {
  const action = sessionMenuItems({ ...state, surface: "sidebar", canDelete: false }).find(
    (id): id is SessionQuickAction["id"] => id === "open-beside" || id === "move-to-tab",
  );
  return action ? { id: action, label: MENU_LABELS[action] } : null;
}

export function isCtrlEnterChord(event: {
  code: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}): boolean {
  return (
    (event.code === "Enter" || event.code === "NumpadEnter") &&
    event.ctrlKey &&
    !event.shiftKey &&
    !event.altKey &&
    !event.metaKey
  );
}
