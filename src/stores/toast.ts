import { atom } from "jotai";
import type { ReactNode } from "react";
import { Toast as ToastPrimitive } from "@base-ui/react/toast";
import { recordToast } from "./notifications";

export interface Toast {
  /// Raising a live id replaces that toast in place.
  id?: string;
  message: string;
  description?: ReactNode;
  type: "success" | "error" | "info";
  action?: { label: string; onClick: () => void };
  /// `null` keeps the toast until the user closes it or the app dismisses it.
  duration?: number | null;
  /// Runs on any close except through the action button or a replacement.
  onClose?: () => void;
  skipHistory?: boolean;
  /// History text for a description that is not a plain string.
  historyDescription?: string;
}

const DEFAULT_DURATION_MS = 6000;
const MAX_TRANSIENT = 3;

export const toastManager = ToastPrimitive.createToastManager();

type LiveToast = Toast & { id: string };

interface ToastFocus {
  closing: () => void;
  settle: () => void;
}

/// Oldest first. A replacement keeps its position.
const live = new Map<string, LiveToast>();
let seq = 0;
let ready = false;
let regionFocused = false;
// Registered by the key guard, so this module stays free of the terminal and the app stores,
// which import it.
let toastFocus: ToastFocus | null = null;

export function bindToastFocus(focus: ToastFocus | null): void {
  toastFocus = focus;
}

export const hasToasts = (): boolean => live.size > 0;
export const isToastOpen = (id: string): boolean => live.has(id);

/// The library's own focus pause needs `:focus-visible`, which WebKitGTK often withholds.
function timeoutFor(toast: LiveToast): number {
  if (regionFocused || toast.duration === null) return 0;
  return toast.duration ?? DEFAULT_DURATION_MS;
}

function show(toast: LiveToast): void {
  // Every key is passed, also as undefined: the library merges a replacement over the old toast.
  toastManager.add({
    id: toast.id,
    type: toast.type,
    title: toast.message,
    description: toast.description,
    timeout: timeoutFor(toast),
    actionProps: toast.action && { children: toast.action.label, onClick: () => runAction(toast) },
    onClose: () => closed(toast),
  });
}

function closed(toast: LiveToast): void {
  toastFocus?.closing();
  if (live.get(toast.id) !== toast) return;
  live.delete(toast.id);
  toast.onClose?.();
}

function runAction(toast: LiveToast): void {
  if (live.get(toast.id) !== toast) return;
  live.delete(toast.id);
  toastManager.close(toast.id);
  // Focus goes back before the callback, which may move it somewhere else.
  toastFocus?.settle();
  toast.action?.onClick();
}

export function dismissToast(id: string): void {
  const toast = live.get(id);
  if (!toast) return;
  if (ready) toastManager.close(id);
  else closed(toast);
}

/// Toasts raised before the provider subscribes would be lost, so the region announces itself.
export function setToasterReady(value: boolean): void {
  ready = value;
  if (ready) for (const toast of live.values()) show(toast);
}

export function setRegionFocused(focused: boolean): void {
  if (regionFocused === focused) return;
  regionFocused = focused;
  if (!ready) return;
  for (const toast of live.values()) {
    if (toast.duration !== null) toastManager.update(toast.id, { timeout: timeoutFor(toast) });
  }
}

/// A replacement without an action unmounts the button that may hold the focus.
function keepFocusOnToast(id: string): void {
  const active = typeof document === "undefined" ? null : document.activeElement;
  if (!active?.hasAttribute("data-toast-action")) return;
  const root = active.closest<HTMLElement>("[data-toast-id]");
  if (root?.dataset.toastId === id) root.focus();
}

/// The library limit is off: it disables the oldest toast by age alone, an Undo included.
function capTransient(raised: string): void {
  const transient = [...live.values()].filter((toast) => !toast.action && toast.duration !== null);
  const excess = Math.max(0, transient.length - MAX_TRANSIENT);
  for (const toast of transient.filter((t) => t.id !== raised).slice(0, excess)) dismissToast(toast.id);
}

export const toastsAtom = atom(
  () => [],
  (_get, set, toast: Toast): string => {
    const id = toast.id ?? `toast-${(seq += 1)}`;
    const next: LiveToast = { ...toast, id };
    if (live.has(id) && !next.action) keepFocusOnToast(id);
    live.set(id, next);
    if (ready) show(next);
    recordToast(set, next);
    capTransient(id);
    return id;
  },
);
