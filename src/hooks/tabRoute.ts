export type TabRoute = "terminal" | "quake" | "native" | "consume";

export const NATIVE_TAB_ATTR = "data-native-tab";

export function tabRoute(target: Element | null): TabRoute {
  if (!target) return "consume";
  if (target.closest("[data-terminal-find]")) return "native";
  if (target.closest("[data-focus-zone='terminal']")) return "terminal";
  if (target.closest("[data-focus-zone='quake']")) return "quake";
  const inTextInput = target.tagName === "INPUT"
    || target.tagName === "TEXTAREA"
    || !!target.closest(".cm-editor")
    || target.getAttribute("contenteditable") === "true";
  // The worktree gate is a self-contained form (prompt → branch → agent →
  // preset → buttons): native Tab lets the user move off the picker triggers.
  if (inTextInput || target.closest(`[data-focus-zone='worktree-gate'], [${NATIVE_TAB_ATTR}]`)) {
    return "native";
  }
  return "consume";
}
