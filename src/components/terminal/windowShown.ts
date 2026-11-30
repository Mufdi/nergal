export interface WindowShownDeps {
  documentHidden: () => boolean;
  onVisibilityChange: (listener: () => void) => () => void;
  onWindowChange: (listener: () => void) => () => void;
  isMinimized: () => Promise<boolean>;
  now?: () => number;
}

export interface WindowShown {
  isShown(): boolean;
  recheck(): void;
  subscribe(listener: () => void): () => void;
  dispose(): void;
}

const RECHECK_MS = 1000;

export function createWindowShown(deps: WindowShownDeps): WindowShown {
  let shown = !deps.documentHidden();
  const now = deps.now ?? Date.now;
  let seq = 0;
  let inFlight = false;
  let again = false;
  let lastRecheck = -Infinity;
  const listeners = new Set<() => void>();

  function set(next: boolean): void {
    if (next === shown) return;
    shown = next;
    if (next) listeners.forEach((l) => l());
  }

  const offVisibility = deps.onVisibilityChange(() => set(!deps.documentHidden()));
  // WebKitGTK leaves document.hidden true after a deiconify, so only the window's own minimized state is trusted here.
  function query(): void {
    // A resize burst fires one event per frame; coalescing keeps a single IPC in flight.
    if (inFlight) {
      again = true;
      return;
    }
    inFlight = true;
    const mine = ++seq;
    const settle = () => {
      inFlight = false;
      if (again) {
        again = false;
        query();
      }
    };
    deps.isMinimized().then(
      (minimized) => {
        if (mine === seq) set(!minimized);
        settle();
      },
      settle,
    );
  }

  const offWindow = deps.onWindowChange(query);

  return {
    isShown: () => shown,
    // A false flag has no event guaranteed to clear it, so draws and ticks probe the window directly, throttled.
    recheck() {
      if (shown) return;
      const t = now();
      if (t - lastRecheck < RECHECK_MS) return;
      lastRecheck = t;
      query();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    dispose() {
      offVisibility();
      offWindow();
      listeners.clear();
    },
  };
}

export interface WindowState {
  isMinimized: () => Promise<boolean>;
  isFocused: () => Promise<boolean>;
}

// A covered or other-workspace window is not minimized, so minimized alone cannot tell it from a visible one; requiring focus keeps it hidden until it is focused again.
export function isHiddenProbe(win: WindowState): () => Promise<boolean> {
  return async () => (await win.isMinimized()) || !(await win.isFocused());
}

// A focus loss is not evidence the window is shown, and forwarding it would let the probe flip a hidden window back to shown.
export function onlyFocusGained(listener: () => void): (event: { payload: boolean }) => void {
  return (event) => {
    if (event.payload) listener();
  };
}
