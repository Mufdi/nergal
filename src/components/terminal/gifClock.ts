export interface ClockState {
  frame: number;
  due: number;
}

export function normalizeDelay(ms: number): number {
  return ms;
}

export function advance(state: ClockState, _delays: readonly number[], _now: number): ClockState {
  return state;
}

export function rebase(state: ClockState, _delays: readonly number[], _now: number): ClockState {
  return state;
}
