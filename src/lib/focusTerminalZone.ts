import * as terminalService from "@/components/terminal/terminalService";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";

export function focusTerminalZone(): void {
  appStore.set(focusZoneAtom, "terminal");
  // Base UI settles focus right after a menu closes; focusing in the same tick would lose to it.
  requestAnimationFrame(() => terminalService.focusActive());
}
