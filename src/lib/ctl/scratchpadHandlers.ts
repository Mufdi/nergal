import type { CtlHandlers } from "./runRequest";

export const scratchpadHandlers: CtlHandlers = {
  "scratchpad.editors": () => ({ mounted: [], dirty: [] }),
};
