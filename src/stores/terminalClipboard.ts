import type { Toast } from "./toast";

export type ClipboardOutcome = "copied" | "blocked";

export type ClipboardLastShown = Readonly<Partial<Record<ClipboardOutcome, number>>>;

const DEDUPE_MS = 1000;

const TOASTS: Record<ClipboardOutcome, Toast> = {
  copied: { message: "Copied to clipboard", type: "success" },
  blocked: { message: "Clipboard write blocked: over 1 MiB", type: "error" },
};

export function clipboardNotice(
  lastShown: ClipboardLastShown,
  outcome: ClipboardOutcome,
  now: number,
): { toast: Toast | null; next: ClipboardLastShown } {
  const last = lastShown[outcome];
  if (last !== undefined && now - last < DEDUPE_MS) return { toast: null, next: lastShown };
  return { toast: TOASTS[outcome], next: { ...lastShown, [outcome]: now } };
}
