export interface DiffViewport {
  width: number;
  height: number;
}

// happy-dom has no layout, so tests replace these functions with fixed sizes.
export const diffMetrics = {
  viewport(el: HTMLElement): DiffViewport {
    return { width: el.clientWidth, height: el.clientHeight };
  },
  charWidth(probe: HTMLElement): number {
    const count = probe.textContent?.length ?? 0;
    return count === 0 ? 0 : probe.getBoundingClientRect().width / count;
  },
  /** `null` keeps the computed height. */
  itemHeight(el: HTMLElement): number | null {
    // The layout height: a bounding rect is scaled while a transform animates the view.
    const height = parseFloat(getComputedStyle(el).height);
    return height > 0 ? height : null;
  },
  observe(el: Element, callback: () => void): () => void {
    const observer = new ResizeObserver(callback);
    observer.observe(el);
    return () => observer.disconnect();
  },
};

export const diffProbe = {
  blockRendered(_key: string): void {},
};
