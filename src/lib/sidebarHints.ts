import { chordContinuation, isChord } from "@/lib/keymap";

export interface SidebarRowHint {
  keys: string[];
  label: string;
}

export type HintsEvent = "keyboard-entry" | "key-in-zone" | "zone-left";
export type SidebarEntryClass = "keyboard-entry" | "zone-left" | "none";
export type SidebarHintMode = "full" | "keys" | "hidden";

const FULL_MIN_WIDTH = 200;
const KEYS_MIN_WIDTH = 120;
const DEFAULT_LEADER = "ctrl+space";

export function sidebarRowHints(): SidebarRowHint[] {
  return [
    { keys: ["arrowup", "arrowdown"], label: "navigate" },
    { keys: ["enter"], label: "open" },
    { keys: ["ctrl+enter"], label: "open beside" },
    { keys: ["r"], label: "rename" },
    { keys: ["d"], label: "delete" },
    { keys: ["x"], label: "clear chats" },
  ];
}

export function nextHintsArmed(prev: boolean, event: HintsEvent): boolean {
  if (event === "zone-left") return false;
  if (event === "keyboard-entry" || event === "key-in-zone") return true;
  return prev;
}

export function classifySidebarEntry(args: {
  prevZone: string;
  nextZone: string;
  keyboardSignal: boolean;
}): SidebarEntryClass {
  const { prevZone, nextZone, keyboardSignal } = args;
  if (prevZone === "sidebar" && nextZone !== "sidebar") return "zone-left";
  if (prevZone !== "sidebar" && nextZone === "sidebar" && keyboardSignal) return "keyboard-entry";
  return "none";
}

export function hintWidthBand(widthPx: number): SidebarHintMode {
  if (widthPx >= FULL_MIN_WIDTH) return "full";
  if (widthPx >= KEYS_MIN_WIDTH) return "keys";
  return "hidden";
}

export function sidebarHintMode(
  collapsed: boolean,
  focusZone: string,
  armed: boolean,
  widthPx: number,
): SidebarHintMode {
  if (collapsed || focusZone !== "sidebar" || !armed) return "hidden";
  return hintWidthBand(widthPx);
}

export function chordHintKeys(registry: { id: string; keys: string }[], id: string): string[] {
  const keys = registry.find((s) => s.id === id)?.keys;
  if (!keys) return [];
  if (!isChord(keys)) return [keys];
  const leader = registry.find((s) => s.id === "leader")?.keys ?? DEFAULT_LEADER;
  if (!leader) return [];
  const continuation = chordContinuation(keys);
  return continuation ? [leader, continuation] : [];
}
