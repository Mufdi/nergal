import type { CtlHandlers } from "./runRequest";

function notImplemented(name: string): never {
  throw new Error(`${name} is not implemented`);
}

export const keymapHandlers: CtlHandlers = {
  "keymap.list": () => notImplemented("keymap.list"),
  "keymap.set": () => notImplemented("keymap.set"),
  "keymap.reset": () => notImplemented("keymap.reset"),
  "keymap.reset-all": () => notImplemented("keymap.reset-all"),
};
