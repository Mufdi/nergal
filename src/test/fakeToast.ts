import { atom } from "jotai";
import type { ReactNode } from "react";
import { recordToast } from "@/stores/notifications";

/// Stand-in for the whole toast facade: `vi.mock("@/stores/toast", () => import("@/test/fakeToast"))`.

export interface Toast {
  id?: string;
  message: string;
  description?: ReactNode;
  type: "success" | "error" | "info";
  action?: { label: string; onClick: () => void };
  duration?: number | null;
  onClose?: () => void;
  skipHistory?: boolean;
  historyDescription?: string;
}

export type RaisedToast = Toast & { id: string };

interface Records {
  seq: number;
  /// Every raise in order, replacements included.
  raised: RaisedToast[];
  /// Toasts on screen, oldest first. The fake never expires one: a test closes it.
  live: RaisedToast[];
  /// Ids passed to `dismissToast`, also when no such toast was live.
  dismissed: string[];
}

// On globalThis so the records survive `vi.resetModules()`: the autosave tests import the app again
// on each launch.
const holder = globalThis as typeof globalThis & { __fakeToast?: Records };
export const fakeToast: Records = (holder.__fakeToast ??= { seq: 0, raised: [], live: [], dismissed: [] });

export function resetFakeToast(): void {
  fakeToast.seq = 0;
  fakeToast.raised.length = 0;
  fakeToast.live.length = 0;
  fakeToast.dismissed.length = 0;
}

function take(id: string): RaisedToast | undefined {
  const index = fakeToast.live.findIndex((toast) => toast.id === id);
  return index < 0 ? undefined : fakeToast.live.splice(index, 1)[0];
}

function requireLive(id: string): RaisedToast {
  const toast = take(id);
  if (!toast) {
    throw new Error(`no live toast "${id}"; live: ${fakeToast.live.map((t) => t.id).join(", ") || "none"}`);
  }
  return toast;
}

export const toastsAtom = atom(
  () => [],
  (_get, set, toast: Toast): string => {
    const raised: RaisedToast = { ...toast, id: toast.id ?? `toast-${(fakeToast.seq += 1)}` };
    fakeToast.raised.push(raised);
    const index = fakeToast.live.findIndex((live) => live.id === raised.id);
    if (index < 0) fakeToast.live.push(raised);
    else fakeToast.live[index] = raised;
    recordToast(set, raised);
    return raised.id;
  },
);

export function dismissToast(id: string): void {
  fakeToast.dismissed.push(id);
  take(id)?.onClose?.();
}

export const isToastOpen = (id: string): boolean => fakeToast.live.some((toast) => toast.id === id);
export const hasToasts = (): boolean => fakeToast.live.length > 0;
export const setToasterReady = (_ready: boolean): void => {};
export const setRegionFocused = (_focused: boolean): void => {};
export const toastManager = {};

/// Presses the action button: the toast closes first, without `onClose`, then the action runs.
export function pressToastAction(id: string): void {
  const toast = requireLive(id);
  if (!toast.action) throw new Error(`toast "${id}" has no action`);
  toast.action.onClick();
}

/// Presses the close button.
export function closeToast(id: string): void {
  requireLive(id).onClose?.();
}
