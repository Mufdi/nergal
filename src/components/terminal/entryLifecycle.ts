export interface HideTarget {
  images: { releaseAll(): void };
  animations: { stopAll(): void };
}

export interface DisposeTarget {
  images: { dispose(): void };
  animations: { stopAll(): void };
  cursorBlink: { dispose(): void };
}

export function hideResources(entry: HideTarget): void {
  entry.animations.stopAll();
  entry.images.releaseAll();
}

export function disposeResources(entry: DisposeTarget): void {
  entry.animations.stopAll();
  entry.images.dispose();
  entry.cursorBlink.dispose();
}

export interface DestroyEpochs {
  current(sessionId: string): number;
  bump(sessionId: string): void;
  isStale(sessionId: string, epoch: number): boolean;
}

export function createDestroyEpochs(): DestroyEpochs {
  const epochs = new Map<string, number>();
  const current = (sessionId: string) => epochs.get(sessionId) ?? 0;
  return {
    current,
    bump: (sessionId) => epochs.set(sessionId, current(sessionId) + 1),
    isStale: (sessionId, epoch) => current(sessionId) !== epoch,
  };
}
