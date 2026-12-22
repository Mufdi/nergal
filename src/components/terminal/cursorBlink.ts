export const BLINK_MS = 530;

export function blinkAllowed(state: { focused: boolean; onScreen: boolean; cursorVisible: boolean; reducedMotion: boolean }): boolean {
  return state.focused && state.onScreen && state.cursorVisible && !state.reducedMotion;
}

export interface CursorBlinkDeps {
  shouldRun(): boolean;
  repaint(): void;
  setInterval(fn: () => void, ms: number): number;
  clearInterval(id: number): void;
}

export interface CursorBlink {
  reconcile(wantsBlink: boolean): void;
  activity(): void;
  stop(): void;
  dispose(): void;
  visible(): boolean;
}

export function createCursorBlink(deps: CursorBlinkDeps): CursorBlink {
  let timer: number | null = null;
  let phaseVisible = true;

  function clear(): void {
    if (timer === null) return;
    deps.clearInterval(timer);
    timer = null;
  }

  function stop(): void {
    clear();
    if (phaseVisible) return;
    phaseVisible = true;
    deps.repaint();
  }

  function tick(): void {
    if (!deps.shouldRun()) {
      stop();
      return;
    }
    phaseVisible = !phaseVisible;
    deps.repaint();
  }

  return {
    reconcile(wantsBlink) {
      const run = wantsBlink && deps.shouldRun();
      if (run && timer === null) {
        phaseVisible = true;
        timer = deps.setInterval(tick, BLINK_MS);
      } else if (!run && timer !== null) {
        stop();
      }
    },
    activity() {
      if (timer === null) return;
      phaseVisible = true;
      clear();
      timer = deps.setInterval(tick, BLINK_MS);
    },
    stop,
    dispose: clear,
    visible: () => phaseVisible,
  };
}
