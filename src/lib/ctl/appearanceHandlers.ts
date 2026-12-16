import type { CtlHandlers } from "./runRequest";

function notImplemented(name: string): never {
  throw new Error(`${name} is not implemented`);
}

export const appearanceHandlers: CtlHandlers = {
  "theme.custom-create": () => notImplemented("theme.custom-create"),
  "theme.custom-update": () => notImplemented("theme.custom-update"),
  "theme.custom-delete": () => notImplemented("theme.custom-delete"),
};
