export const OVERLAY_WATCH_FRAMES = 4;

export interface OverlayWatch {
  tabId: string;
  framesLeft: number;
}

export interface OverlayWatchStep {
  watch: OverlayWatch | null;
  release: boolean;
}

/// A `Ctrl+Shift` surface only hides the page in some layouts. When the page is still shown a
/// few frames after the chord, nothing will ever close over it, so the backend's memory of the
/// page holding focus is stale and must be dropped or a later modal close would steal focus.
export function stepOverlayWatch(watch: OverlayWatch | null, pageVisible: boolean): OverlayWatchStep {
  if (!watch) return { watch: null, release: false };
  if (!pageVisible) return { watch: null, release: false };
  if (watch.framesLeft <= 1) return { watch: null, release: true };
  return { watch: { ...watch, framesLeft: watch.framesLeft - 1 }, release: false };
}

export function startOverlayWatch(tabId: string): OverlayWatch {
  return { tabId, framesLeft: OVERLAY_WATCH_FRAMES };
}
