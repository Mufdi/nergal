import { appStore } from "@/stores/jotaiStore";
import { clearNotificationsAtom, notificationHistoryAtom } from "@/stores/notifications";
import type { CtlHandlers } from "./runRequest";

const DEFAULT_LIMIT = 50;
const MAX_LIMIT = 100;

export const notificationHandlers: CtlHandlers = {
  "notification.history": (args) => {
    const asked = typeof args.limit === "number" && args.limit > 0 ? Math.floor(args.limit) : DEFAULT_LIMIT;
    const entries = appStore
      .get(notificationHistoryAtom)
      .slice(0, Math.min(asked, MAX_LIMIT))
      .map((e) => ({ message: e.message, type: e.type, ts: e.ts }));
    return { entries };
  },
  "notification.clear": () => {
    appStore.set(clearNotificationsAtom);
    return { cleared: true };
  },
};
