import { atom, type Setter } from "jotai";
import type { ReactNode } from "react";

export interface NotificationEntry {
  id: string;
  message: string;
  description?: string;
  type: "success" | "error" | "info";
  ts: number;
}

const MAX_HISTORY = 100;

/// In-memory log of every toast — a passive history the user consults on
/// demand, not an unread queue. Cleared on app restart (toasts are ephemeral
/// status messages; losing them on close is fine). Newest first, capped.
export const notificationHistoryAtom = atom<NotificationEntry[]>([]);

/// Open state of the StatusBar notification-history popover. Lifted out of the
/// component so the `leader h` shortcut can toggle it (mirrors
/// `portsPopoverOpenAtom`).
export const notificationHistoryOpenAtom = atom(false);

let seq = 0;

export const pushNotificationAction = atom(
  null,
  (get, set, entry: Omit<NotificationEntry, "id" | "ts">) => {
    seq += 1;
    const next: NotificationEntry = { ...entry, id: `n${Date.now()}-${seq}`, ts: Date.now() };
    set(notificationHistoryAtom, [next, ...get(notificationHistoryAtom)].slice(0, MAX_HISTORY));
  },
);

interface RecordableToast {
  message: string;
  description?: ReactNode;
  /// History text for a description that is not a plain string, such as a live countdown.
  historyDescription?: string;
  type: NotificationEntry["type"];
  skipHistory?: boolean;
}

/// Shared by the toast facade and its test fake, so a test sees the history the app would write.
export function recordToast(set: Setter, toast: RecordableToast): void {
  if (toast.skipHistory) return;
  set(pushNotificationAction, {
    message: toast.message,
    description:
      toast.historyDescription ?? (typeof toast.description === "string" ? toast.description : undefined),
    type: toast.type,
  });
}

export const clearNotificationsAtom = atom(null, (_get, set) => {
  set(notificationHistoryAtom, []);
});
