import { subscribeDecorations } from "@/lib/diffHighlight";

const listeners = new Set<() => void>();
let pressed = false;

function handle(e: Event) {
  if (e instanceof MouseEvent && e.button === 0) pressed = e.type === "mousedown";
  listeners.forEach((listener) => listener());
}

const EVENTS = ["selectionchange", "mousedown", "mouseup"];

export function subscribeLook(listener: () => void): () => void {
  if (listeners.size === 0) EVENTS.forEach((type) => document.addEventListener(type, handle, true));
  listeners.add(listener);
  const stop = subscribeDecorations(listener);
  return () => {
    stop();
    listeners.delete(listener);
    if (listeners.size === 0) EVENTS.forEach((type) => document.removeEventListener(type, handle, true));
  };
}

/// Decorating a line replaces its text nodes, which drops a selection end inside them. A caret
/// counts only while the button is down, or a click would leave its line plain for good.
export function holdsSelectionEnd(el: Element | null): boolean {
  const selection = window.getSelection();
  if (!el || !selection || (selection.isCollapsed && !pressed)) return false;
  return el.contains(selection.anchorNode) || el.contains(selection.focusNode);
}
