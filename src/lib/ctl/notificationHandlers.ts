import type { CtlHandlers } from "./runRequest";

function notImplemented(name: string): never {
  throw new Error(`${name} is not implemented`);
}

export const notificationHandlers: CtlHandlers = {
  "notification.history": () => notImplemented("notification.history"),
  "notification.clear": () => notImplemented("notification.clear"),
};
