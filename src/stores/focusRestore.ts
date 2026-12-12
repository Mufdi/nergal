export interface FocusableElement {
  tagName: string;
  focus(options?: { preventScroll?: boolean }): void;
  getAttribute(name: string): string | null;
  closest(selector: string): unknown;
}

export interface FocusDocument {
  activeElement: FocusableElement | null;
}

export function captureFocus(_doc: FocusDocument): () => void {
  return () => {};
}
