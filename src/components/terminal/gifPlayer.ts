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
  lastTick: number;
  throttled: boolean;
}

export const MIN_TICK_MS = 33;

// The tick ceiling delays ticks past their frame's deadline, so frames whose time already elapsed are skipped instead of played late.
function catchUp(state: ClockState, delays: readonly number[], now: number): ClockState {
  let frame = state.frame;
  let due = state.due;
  for (let i = 0; i < delays.length; i++) {
    frame = (frame + 1) % delays.length;
    due += normalizeDelay(delays[frame]);
    if (due > now) break;
  }
  return { frame, due: Math.max(due, now) };
}

export function createGifPlayer(opts: GifPlayerOptions): GifPlayer {
  const states = new Map<string, HashState>();

  function schedule(hash: string, state: HashState, delays: readonly number[]): void {
    const now = opts.now();
    const ceiling = state.lastTick + MIN_TICK_MS - now;
    const wait = Math.max(0, state.due - now, ceiling);
    state.throttled = ceiling > state.due - now;
    state.timer = opts.setTimeout(() => tick(hash, delays), wait);
  }

  function tick(hash: string, delays: readonly number[]): void {
    const state = states.get(hash);
    if (!state) return;
    state.timer = null;
    try {
      if (!opts.shouldRun(hash)) return;
    } catch (err) {
      console.warn("gif shouldRun failed", err);
      return;
    }
    const now = opts.now();
    const next = state.throttled ? catchUp(state, delays, now) : advance(state, delays, now);
    state.frame = next.frame;
    state.due = next.due;
    state.lastTick = now;
    state.ticking = true;
    try {
      opts.onFrame(hash);
    } catch (err) {
      console.warn("gif onFrame failed", err);
      return;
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
        state = { frame: 0, due: 0, timer: null, ticking: false, lastTick: -Infinity, throttled: false };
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
