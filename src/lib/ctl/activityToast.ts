export type CtlToastEvent =
  | { type: "activity"; outcome: string; read_only: boolean; caller_label: string }
  | { type: "switch-changed" };

export interface ToastDecision {
  toast: boolean;
  lastRefusedToastAt: Record<string, number>;
}

export function shouldToast(
  _event: CtlToastEvent,
  _lastRefusedToastAt: Record<string, number>,
  _now: number,
): ToastDecision {
  throw new Error("not implemented");
}
