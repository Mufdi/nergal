import * as terminalService from "@/components/terminal/terminalService";
import { hasOpenDialog } from "@/lib/dialogOpen";
import { focusTerminalZone } from "@/lib/focusTerminalZone";
import { bindToastFocus, dismissToast, hasToasts, isToastOpen } from "@/stores/toast";

const REGION = "[data-toast-region]";
const TOAST = "[data-toast-id]";
const OPEN_TOAST = `${TOAST}:not([inert])`;
// The full views of zen mode are dialogs without a focus trap, so F6 works in them. The command
// palette is modal without the dialog role.
const F6_BLOCKERS = '[data-slot="dialog-content"], [role="dialog"]:not([data-zen-view]), [data-command-palette]';
const NATIVE_KEYS = new Set([
  "Tab", "Enter", "NumpadEnter", "Space", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
  "PageUp", "PageDown", "Home", "End",
]);

const ARROW_SCROLL_PX = 32;

let returnTarget: HTMLElement | null = null;
let closingFocused = false;

const regionOf = (node: EventTarget | null) => (node instanceof Element ? node.closest(REGION) : null);

const isModified = (event: KeyboardEvent) => event.shiftKey || event.ctrlKey || event.altKey || event.metaKey;

function remember(element: Element | null): void {
  returnTarget = element instanceof HTMLElement && element !== document.body ? element : null;
}

function leaveToastRegion(): void {
  const target = returnTarget;
  if (target?.isConnected) target.focus({ preventScroll: true });
  if (target && document.activeElement === target) return;
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  if (terminalService.hasActiveTerminal() && !hasOpenDialog()) focusTerminalZone();
}

/// Runs while the focus has not moved yet; the library moves or drops it right after.
function noteToastClosing(): void {
  if (!regionOf(document.activeElement)) return;
  closingFocused = true;
  queueMicrotask(settleToastFocus);
}

function settleToastFocus(): void {
  if (!closingFocused) return;
  closingFocused = false;
  const active = document.activeElement;
  const toast = active?.closest<HTMLElement>(TOAST);
  if (toast ? isToastOpen(toast.dataset.toastId ?? "") : regionOf(active) && hasToasts()) return;
  leaveToastRegion();
}

function leavesRegion(event: KeyboardEvent, region: Element, target: Element): boolean {
  if (event.ctrlKey || event.altKey || event.metaKey) return false;
  if (event.code === "F6") return !event.shiftKey;
  if (event.code !== "Tab") return false;
  if (event.shiftKey) return !target.closest(TOAST) || target === region.querySelector(OPEN_TOAST);
  const buttons = region.querySelectorAll(`${OPEN_TOAST} button`);
  return target === buttons[buttons.length - 1];
}

/// The focus sits on the toast or a button, never on the scroller, so the native keys would scroll
/// the whole list instead.
function scrollDescription(event: KeyboardEvent, target: Element): boolean {
  if (isModified(event)) return false;
  const description = target.closest(TOAST)?.querySelector<HTMLElement>("[data-toast-description]");
  if (!description || description.scrollHeight <= description.clientHeight) return false;
  const steps: Record<string, number> = {
    ArrowUp: -ARROW_SCROLL_PX,
    ArrowDown: ARROW_SCROLL_PX,
    PageUp: -description.clientHeight,
    PageDown: description.clientHeight,
  };
  const step = steps[event.code];
  if (step === undefined) return false;
  description.scrollTop += step;
  return true;
}

function onKeyCapture(event: KeyboardEvent): void {
  const region = regionOf(event.target);
  if (!region) {
    if (event.code === "F6" && !isModified(event)) remember(document.activeElement);
    return;
  }
  // App handlers are gated by zone, not by target: none of them may see a key meant for a toast.
  event.stopImmediatePropagation();
  const target = event.target as Element;
  if (event.code === "Escape") {
    event.preventDefault();
    const id = target.closest<HTMLElement>(TOAST)?.dataset.toastId;
    if (id) dismissToast(id);
    else leaveToastRegion();
    return;
  }
  if (scrollDescription(event, target)) {
    event.preventDefault();
    return;
  }
  if (leavesRegion(event, region, target)) {
    event.preventDefault();
    leaveToastRegion();
    return;
  }
  const copies = (event.ctrlKey || event.metaKey) && event.code === "KeyC";
  if (!copies && !NATIVE_KEYS.has(event.code)) event.preventDefault();
}

/// Bubble phase, after the terminal and the dispatcher, and ahead of the library's own F6 listener,
/// which skips a prevented event.
function onKeyBubble(event: KeyboardEvent): void {
  if (event.code !== "F6" || regionOf(event.target)) return;
  // The library keeps listening while the last toast animates out.
  if (!hasToasts() || isModified(event) || document.querySelector(F6_BLOCKERS)) event.preventDefault();
}

function onFocusIn(event: FocusEvent): void {
  const from = event.relatedTarget;
  if (from instanceof Element && regionOf(event.target) && !regionOf(from)) remember(from);
}

/// Install before React renders, so these listeners run before every app listener.
export function installToastKeyGuard(): () => void {
  window.addEventListener("keydown", onKeyCapture, true);
  window.addEventListener("keydown", onKeyBubble);
  document.addEventListener("focusin", onFocusIn, true);
  bindToastFocus({ closing: noteToastClosing, settle: settleToastFocus });
  return () => {
    window.removeEventListener("keydown", onKeyCapture, true);
    window.removeEventListener("keydown", onKeyBubble);
    document.removeEventListener("focusin", onFocusIn, true);
    bindToastFocus(null);
    returnTarget = null;
    closingFocused = false;
  };
}
