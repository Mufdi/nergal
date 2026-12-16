export type CtlToastEvent =
  | { type: "activity"; outcome: string; read_only: boolean; caller_label: string; source?: string }
  | { type: "switch-changed" };

export interface ToastDecision {
  toast: boolean;
  lastRefusedToastAt: Record<string, number>;
}

const REFUSED_TOAST_WINDOW_MS = 30_000;

export function shouldToast(
  event: CtlToastEvent,
  lastRefusedToastAt: Record<string, number>,
  now: number,
): ToastDecision {
  if (event.type === "switch-changed") return { toast: true, lastRefusedToastAt };
  if (event.source === "browser") return { toast: false, lastRefusedToastAt };
  if (event.outcome === "refused") {
    const last = lastRefusedToastAt[event.caller_label];
    if (last !== undefined && now - last < REFUSED_TOAST_WINDOW_MS) {
      return { toast: false, lastRefusedToastAt };
    }
    return { toast: true, lastRefusedToastAt: { ...lastRefusedToastAt, [event.caller_label]: now } };
  }
  const executed = event.outcome === "ok" || event.outcome === "error";
  return { toast: executed && !event.read_only, lastRefusedToastAt };
}
