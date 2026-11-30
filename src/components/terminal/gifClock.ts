export interface ClockState {
  frame: number;
  due: number;
}

const MIN_DELAY_MS = 10;
const FALLBACK_DELAY_MS = 100;

// Browsers treat GIF delays of 10 ms or less as 100 ms, so files authored with 0 do not play at full speed.
export function normalizeDelay(ms: number): number {
  return ms <= MIN_DELAY_MS ? FALLBACK_DELAY_MS : ms;
}

export function advance(state: ClockState, delays: readonly number[], now: number): ClockState {
  const next = (state.frame + 1) % delays.length;
  return { frame: next, due: Math.max(state.due + normalizeDelay(delays[next]), now) };
}

export function rebase(state: ClockState, delays: readonly number[], now: number): ClockState {
  return { frame: state.frame, due: now + normalizeDelay(delays[state.frame]) };
}
