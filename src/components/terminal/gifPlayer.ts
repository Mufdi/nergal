import { advance, normalizeDelay, type ClockState } from "./gifClock";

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

interface HashState extends ClockState {
  timer: number | null;
  ticking: boolean;
}

export function createGifPlayer(opts: GifPlayerOptions): GifPlayer {
  const states = new Map<string, HashState>();

  function schedule(hash: string, state: HashState, delays: readonly number[]): void {
    const wait = Math.max(0, state.due - opts.now());
    state.timer = opts.setTimeout(() => tick(hash, delays), wait);
  }

  function tick(hash: string, delays: readonly number[]): void {
    const state = states.get(hash);
    if (!state) return;
    state.timer = null;
    if (!opts.shouldRun(hash)) return;
    const next = advance(state, delays, opts.now());
    state.frame = next.frame;
    state.due = next.due;
    state.ticking = true;
    try {
      opts.onFrame(hash);
    } finally {
      state.ticking = false;
    }
    if (states.get(hash) === state) schedule(hash, state, delays);
  }

  return {
    start(hash, delays) {
      if (delays.length < 2) return;
      let state = states.get(hash);
      if (!state) {
        state = { frame: 0, due: 0, timer: null, ticking: false };
        states.set(hash, state);
      }
      if (state.timer !== null || state.ticking) return;
      state.due = opts.now() + normalizeDelay(delays[state.frame % delays.length]);
      schedule(hash, state, delays);
    },
    stop(hash) {
      const state = states.get(hash);
      if (state?.timer == null) return;
      opts.clearTimeout(state.timer);
      state.timer = null;
    },
    forget(hash) {
      const state = states.get(hash);
      if (state?.timer != null) opts.clearTimeout(state.timer);
      states.delete(hash);
    },
    stopAll() {
      for (const hash of states.keys()) this.stop(hash);
    },
    frameOf: (hash) => states.get(hash)?.frame ?? 0,
  };
}
