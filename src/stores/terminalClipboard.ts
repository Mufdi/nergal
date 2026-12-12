import type { Toast } from "./toast";

export type ClipboardOutcome = "copied" | "blocked";

export type ClipboardLastShown = Readonly<Record<string, number>>;

const DEDUPE_MS = 1000;

const TOASTS: Record<ClipboardOutcome, Toast> = {
  copied: { message: "Copied to clipboard", type: "success" },
  blocked: { message: "Clipboard write blocked: over 1 MiB", type: "error" },
};

export function clipboardNotice(
  lastShown: ClipboardLastShown,
  outcome: ClipboardOutcome,
  now: number,
  writer?: string,
): { toast: Toast | null; next: ClipboardLastShown } {
  const key = `${writer ?? ""}\u0000${outcome}`;
  const last = lastShown[key];
  if (last !== undefined && now - last < DEDUPE_MS) return { toast: null, next: lastShown };
  const base = TOASTS[outcome];
  const toast = writer && outcome === "copied" ? { ...base, message: `${writer} wrote to the clipboard` } : base;
  return { toast, next: { ...lastShown, [key]: now } };
}
