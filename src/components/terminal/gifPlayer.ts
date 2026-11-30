export interface GifPlayerOptions {
  now: () => number;
  setTimeout: (fn: () => void, ms: number) => number;
  clearTimeout: (handle: number) => void;
  shouldRun: (hash: string) => boolean;
  onFrame: (hash: string) => void;
}

export interface GifPlayer {
  start(hash: string, delays: readonly number[]): void;
  stop(hash: string): void;
  forget(hash: string): void;
  stopAll(): void;
  frameOf(hash: string): number;
}

export function createGifPlayer(_opts: GifPlayerOptions): GifPlayer {
  return {
    start() {},
    stop() {},
    forget() {},
    stopAll() {},
    frameOf: () => 0,
  };
}
