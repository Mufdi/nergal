export interface FocusableElement {
  tagName: string;
  focus(options?: { preventScroll?: boolean }): void;
  getAttribute(name: string): string | null;
  closest(selector: string): unknown;
}

export interface FocusDocument {
  activeElement: FocusableElement | null;
}

const NOOP = () => {};

export function captureFocus(doc: FocusDocument): () => void {
  const active = doc.activeElement;
  if (!active) return NOOP;
  const isTerminalInput =
    active.tagName === "TEXTAREA" && active.getAttribute("aria-label") === "Terminal input";
  const isFindInput = active.closest("[data-terminal-find]") !== null;
  if (!isTerminalInput && !isFindInput) return NOOP;
  return () => active.focus({ preventScroll: true });
}
