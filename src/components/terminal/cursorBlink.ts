export const BLINK_MS = 530;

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

export function createCursorBlink(_deps: CursorBlinkDeps): CursorBlink {
  return {
    reconcile() {},
    activity() {},
    stop() {},
    dispose() {},
    visible: () => true,
  };
}
