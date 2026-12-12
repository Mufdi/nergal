import type { Toast } from "./toast";

export type ClipboardOutcome = "copied" | "blocked";

export type ClipboardLastShown = Readonly<Partial<Record<ClipboardOutcome, number>>>;

export function clipboardNotice(
  lastShown: ClipboardLastShown,
  _outcome: ClipboardOutcome,
  _now: number,
): { toast: Toast | null; next: ClipboardLastShown } {
  return { toast: null, next: lastShown };
}
