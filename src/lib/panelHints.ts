import type { SidebarRowHint } from "@/lib/sidebarHints";

const KEY_NAMES: Record<string, string> = {
  arrowup: "Up",
  arrowdown: "Down",
  pageup: "Page Up",
  pagedown: "Page Down",
  enter: "Enter",
};

export function hintAriaLabel(hint: SidebarRowHint): string {
  const keys = hint.keys.map((k) => KEY_NAMES[k] ?? k.toUpperCase()).join("/");
  return `${keys} ${hint.label}`;
}
