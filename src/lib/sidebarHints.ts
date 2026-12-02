export interface SidebarRowHint {
  keys: string[];
  label: string;
}

export type HintsEvent = "keyboard-entry" | "key-in-zone" | "zone-left";
export type SidebarEntryClass = "keyboard-entry" | "zone-left" | "none";
export type SidebarHintMode = "full" | "keys" | "hidden";

export function sidebarRowHints(): SidebarRowHint[] {
  return [];
}

export function nextHintsArmed(prev: boolean, _event: HintsEvent): boolean {
  return prev;
}

export function classifySidebarEntry(_args: {
  prevZone: string;
  nextZone: string;
  keyboardSignal: boolean;
}): SidebarEntryClass {
  return "none";
}

export function sidebarHintMode(
  _collapsed: boolean,
  _focusZone: string,
  _armed: boolean,
  _widthPx: number,
): SidebarHintMode {
  return "hidden";
}

export function chordHintKeys(_registry: { id: string; keys: string }[], _id: string): string[] {
  return [];
}
