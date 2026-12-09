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
