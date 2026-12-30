/// `quake` and `activity` are deliberately NOT in the alt+left/right cycle (getVisibleZones):
/// each one opens over or under the terminal and has its own shortcut.
export type FocusZone = "sidebar" | "terminal" | "panel" | "quake" | "activity";

// Same precedence as `detectCurrentZone` in stores/shortcuts.ts: the quake
// overlay and the right panel can sit inside another zone's DOM subtree.
const ORDER: FocusZone[] = ["quake", "activity", "panel", "sidebar", "terminal"];

export function zoneOf(el: { closest(selector: string): unknown } | null): FocusZone | null {
  if (!el) return null;
  return ORDER.find((z) => el.closest(`[data-focus-zone='${z}']`)) ?? null;
}
