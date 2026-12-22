interface ClosestTarget {
  closest(selector: string): unknown;
}

function hasClosest(target: unknown): target is ClosestTarget {
  return typeof (target as ClosestTarget | null)?.closest === "function";
}

export function isFindBarEvent(target: EventTarget | null): boolean {
  return hasClosest(target) && target.closest("[data-terminal-find]") !== null;
}

export type FindBarKeyAction = "next" | "previous" | "close" | "cycle" | null;

export function findBarKeyInput(e: {
  code: string;
  shiftKey: boolean;
  keyCode: number;
  nativeEvent: { isComposing?: boolean };
}): { code: string; shiftKey: boolean; isComposing: boolean } {
  // WebKitGTK sends the Enter that commits a composition after compositionend, with keyCode 229.
  return {
    code: e.code,
    shiftKey: e.shiftKey,
    isComposing: e.nativeEvent.isComposing === true || e.keyCode === 229,
  };
}

export function findBarKeyAction(
  e: { code: string; shiftKey: boolean; isComposing?: boolean },
  onInput: boolean,
): FindBarKeyAction {
  switch (e.code) {
    case "Enter":
    case "NumpadEnter":
      if (!onInput || e.isComposing) return null;
      return e.shiftKey ? "previous" : "next";
    case "Escape":
      return "close";
    case "Tab":
      return "cycle";
    default:
      return null;
  }
}

export function findHostMouseDown(
  e: { stopPropagation(): void },
  deps: { onHostMouseDown(): void; requestFocus(): void },
): void {
  e.stopPropagation();
  deps.onHostMouseDown();
  deps.requestFocus();
}

export function closeFindAndRefocus(
  find: { close(): void } | undefined,
  textarea: { focus(options: { preventScroll: boolean }): void },
): void {
  find?.close();
  textarea.focus({ preventScroll: true });
}

export function scrollIndicatorTop(findOpen: boolean): string {
  return findOpen ? "44px" : "8px";
}

export function scrollSnapKey(
  e: { code: string; shiftKey: boolean; ctrlKey: boolean; altKey: boolean; metaKey: boolean },
  scrollOffset: number,
): boolean {
  if (e.ctrlKey || e.altKey || e.metaKey) return false;
  if (e.code === "End") return e.shiftKey || scrollOffset > 0;
  return e.code === "Escape" && scrollOffset > 0;
}

export function scrollIndicatorText(findOpen: boolean): string {
  return findOpen
    ? "Scrolled — Esc closes search, then End returns"
    : "Scrolled — type or press End to return";
}

export function barHasFocus(onScreen: boolean, hostContainsActive: boolean): boolean {
  return onScreen && hostContainsActive;
}

export function findZoneTarget(
  region: "center" | "quake",
  key: string,
): { paneKey: string | null; zone: "terminal" | "quake" } {
  return region === "quake" ? { paneKey: null, zone: "quake" } : { paneKey: key, zone: "terminal" };
}
