export interface HideTarget {
  images: { releaseAll(): void };
  animations: { stopAll(): void };
}

export interface DisposeTarget {
  images: { dispose(): void };
  animations: { stopAll(): void };
}

export function hideResources(_entry: HideTarget): void {}

export function disposeResources(_entry: DisposeTarget): void {}
