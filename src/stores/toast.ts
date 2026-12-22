import { atom } from "jotai";
import { sileo } from "sileo";
import { pushNotificationAction } from "./notifications";

export interface Toast {
  /// Sileo replaces a live toast with the same id in place, and every toast without one shares a
  /// single default slot, so a burst of toasts would wipe one that carries an Undo button.
  id?: string;
  message: string;
  description?: string;
  type: "success" | "error" | "info";
  /// Optional action button. When present the toast renders via sileo.action
  /// (the only variant with a button) regardless of `type`.
  action?: { label: string; onClick: () => void };
  /// Sileo title-cases every title; a command name such as `agent-control.set` must stay as written.
  literalTitle?: boolean;
  /// `null` keeps the toast until the user acts on it or dismisses it.
  duration?: number | null;
  /// When true the toast pops ephemerally but is NOT mirrored into the
  /// notification history — e.g. "Copied" feedback, which would otherwise
  /// pollute the very popover it was triggered from.
  skipHistory?: boolean;
}

export const toastsAtom = atom(
  () => [],
  (_get, set, toast: Toast) => {
    const opts = {
      id: toast.id,
      title: toast.message,
      description: toast.description,
      fill: "#171717",
      styles: toast.literalTitle ? { title: "normal-case!" } : undefined,
      ...(toast.duration !== undefined && { duration: toast.duration }),
    };
    if (toast.action) {
      const { label, onClick } = toast.action;
      const id = sileo.action({
        ...opts,
        button: {
          title: label,
          onClick: () => {
            sileo.dismiss(id);
            onClick();
          },
        },
      });
    } else {
      switch (toast.type) {
        case "success":
          sileo.success(opts);
          break;
        case "error":
          sileo.error(opts);
          break;
        case "info":
          sileo.info(opts);
          break;
      }
    }
    // Mirror into the notification center so toasts are re-readable later,
    // unless the caller opted out (transient feedback like "Copied").
    if (!toast.skipHistory) {
      set(pushNotificationAction, {
        message: toast.message,
        description: toast.description,
        type: toast.type,
      });
    }
  },
);
