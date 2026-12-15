import type { FocusZone } from "@/lib/focusZoneSync";

/// The browser page lives in the right-panel zone; a move to any other zone must stop the
/// backend from handing GTK focus back to the page, or terminal input could reach it.
export function shouldReleasePageFocus(previous: FocusZone, next: FocusZone): boolean {
  return previous !== next && next !== "panel";
}
