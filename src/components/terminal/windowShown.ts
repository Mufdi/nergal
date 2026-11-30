export interface WindowShownDeps {
  documentHidden: () => boolean;
  onVisibilityChange: (listener: () => void) => () => void;
  onWindowChange: (listener: () => void) => () => void;
  isMinimized: () => Promise<boolean>;
}

export interface WindowShown {
  isShown(): boolean;
  subscribe(listener: () => void): () => void;
  dispose(): void;
}

export function createWindowShown(deps: WindowShownDeps): WindowShown {
  let shown = !deps.documentHidden();
  const listeners = new Set<() => void>();

  function set(next: boolean): void {
    if (next === shown) return;
    shown = next;
    if (next) listeners.forEach((l) => l());
  }

  const offVisibility = deps.onVisibilityChange(() => set(!deps.documentHidden()));
  // WebKitGTK leaves document.hidden true after a deiconify, so only the window's own minimized state is trusted here.
  const offWindow = deps.onWindowChange(() => {
    deps.isMinimized().then(
      (minimized) => set(!minimized),
      () => {},
    );
  });

  return {
    isShown: () => shown,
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
