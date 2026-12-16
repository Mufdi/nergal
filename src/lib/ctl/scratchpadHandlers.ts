import { mountedEditorIds } from "@/components/scratchpad/mountedEditors";
import { scratchpadDirtyAtom } from "@/stores/scratchpad";
import { appStore } from "@/stores/jotaiStore";
import type { CtlHandlers } from "./runRequest";

export const scratchpadHandlers: CtlHandlers = {
  "scratchpad.editors": () => ({
    mounted: mountedEditorIds(),
    dirty: Object.entries(appStore.get(scratchpadDirtyAtom))
      .filter(([, unsaved]) => unsaved)
      .map(([tabId]) => tabId),
  }),
};
