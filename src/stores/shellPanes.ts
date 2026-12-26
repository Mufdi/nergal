import { listen } from "@/lib/tauri";
import { focusedShellId } from "@/lib/paneLayout";
import { parseFreeShellKey } from "@/lib/shellPane";
import * as terminalService from "@/components/terminal/terminalService";
import { appStore } from "./jotaiStore";
import { closeShellPaneAction } from "./panes";
import { disposeShells } from "./shellDisposal";
import { unplacedShellIdsAtom } from "./shellReattach";
import { focusZoneAtom } from "./shortcuts";
import { paneLayoutAtom } from "./workspace";

export { disposeShells, setShellDisposer } from "./shellDisposal";

void listen<string>("shell:exited", (termId) => {
  const shellId = parseFreeShellKey(termId);
  if (shellId === null) return;
  const waiting = appStore.get(unplacedShellIdsAtom);
  if (waiting.includes(shellId)) {
    appStore.set(unplacedShellIdsAtom, waiting.filter((id) => id !== shellId));
    disposeShells([shellId]);
    return;
  }
  const wasFocused = focusedShellId(appStore.get(paneLayoutAtom)) === shellId;
  appStore.set(closeShellPaneAction, shellId);
  if (wasFocused && appStore.get(focusZoneAtom) === "terminal") terminalService.focusActive();
});
