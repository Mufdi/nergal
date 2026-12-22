import type { TerminalKeyEvent } from "@/lib/types";

function isPrintable(key: string): boolean {
  if (key.length !== 1) return false;
  const code = key.charCodeAt(0);
  return code >= 0x20 && code !== 0x7f;
}

export function keyEventPayload(
  e: Pick<KeyboardEvent, "code" | "key" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">,
): TerminalKeyEvent {
  return {
    code: e.code,
    key: e.key,
    text: isPrintable(e.key) ? e.key : undefined,
    ctrl: e.ctrlKey,
    shift: e.shiftKey,
    alt: e.altKey,
    meta: e.metaKey,
  };
}
