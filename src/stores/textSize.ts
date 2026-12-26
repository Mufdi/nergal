import type { FocusZone } from "@/lib/focusZoneSync";
import { saveConfigKey } from "@/lib/configSave";
import { isZenCovering } from "@/lib/zenCover";
import { configAtom, configLoadedAtom } from "@/stores/config";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { appStore } from "@/stores/jotaiStore";
import { terminalFullscreenAtom } from "@/stores/layout";
import { quakeOpenMapAtom } from "@/stores/quake";
import { clampSize, TEXT_SIZES, type SizeLimits, type TextSurface } from "@/stores/textSizeAtoms";
import { activeSessionIdAtom } from "@/stores/workspace";
import { prZenAtom, zenModeAtom } from "@/stores/zenMode";

export { panelTextScaleAtom, terminalFontSizeAtom, TEXT_SIZES, type TextSurface } from "@/stores/textSizeAtoms";
export type TextSizeOp = "increase" | "decrease" | "reset";

export const TEXT_SIZE_OPS: Partial<Record<string, TextSizeOp>> = {
  "text-size-increase": "increase",
  "text-size-decrease": "decrease",
  "text-size-reset": "reset",
};

function nextSize(limits: SizeLimits, current: number, op: TextSizeOp): number {
  const { fallback, step } = limits;
  if (op === "reset") return fallback;
  const next =
    op === "increase" ? (Math.floor(current / step) + 1) * step : (Math.ceil(current / step) - 1) * step;
  return clampSize(limits, next);
}

/// A surface that another surface hides is never the answer, so the order of these rules matters.
function resolveSurface(target: Element | null, lastZone: FocusZone): TextSurface | null {
  // A press with nothing focused lands on the body.
  const el = target?.tagName === "BODY" || target?.tagName === "HTML" ? null : target;
  const sessionId = appStore.get(activeSessionIdAtom);
  if (sessionId && appStore.get(quakeOpenMapAtom)[sessionId]) {
    if (el ? el.closest("[data-focus-zone='quake']") : lastZone === "quake") return "terminal";
  }
  if (appStore.get(terminalFullscreenAtom)) return "terminal";
  if (isZenCovering(appStore.get(zenModeAtom), appStore.get(conflictsZenOpenAtom), appStore.get(prZenAtom))) {
    return "panel";
  }
  if (el) {
    if (el.closest("[data-focus-zone='quake'], [data-focus-zone='terminal']")) return "terminal";
    return el.closest("[data-text-scope='panel']") ? "panel" : null;
  }
  if (lastZone === "terminal" || lastZone === "quake") return "terminal";
  return lastZone === "panel" ? "panel" : null;
}

/// False when no surface takes the size, so the caller can leave the key alone.
export function applyTextSize(op: TextSizeOp, target: Element | null, lastZone: FocusZone): boolean {
  const surface = resolveSurface(target, lastZone);
  if (!surface) return false;
  if (!appStore.get(configLoadedAtom)) return true;
  const limits = TEXT_SIZES[surface];
  const current = clampSize(limits, appStore.get(configAtom)[limits.key]);
  const next = nextSize(limits, current, op);
  if (next === current) return true;
  appStore.set(configAtom, (cfg) => ({ ...cfg, [limits.key]: next }));
  saveConfigKey(limits.key, next);
  return true;
}

/// Matched on the typed character because `+` and `-` sit on different physical keys per layout.
export function textSizeChord(e: KeyboardEvent): TextSizeOp | null {
  if (!e.ctrlKey || e.altKey || e.metaKey) return null;
  if (e.key === "+" || e.code === "NumpadAdd") return "increase";
  // Shift is excluded from here on: Ctrl+Shift+- is the agent's undo.
  if (e.shiftKey) return null;
  // Not any `=`: a Latin American layout types it with Shift+0, the browser toggle.
  if (e.key === "=" && e.code === "Equal") return "increase";
  if (e.key === "-" || e.code === "NumpadSubtract") return "decrease";
  // Numpad 0 without NumLock is Insert, and Ctrl+Insert must stay copy.
  if (e.code === "Digit0" || (e.code === "Numpad0" && e.key === "0")) return "reset";
  return null;
}
