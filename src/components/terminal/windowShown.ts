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

export function createWindowShown(_deps: WindowShownDeps): WindowShown {
  return {
    isShown: () => false,
    subscribe: () => () => {},
    dispose() {},
  };
}
