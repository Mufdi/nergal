import * as terminalService from "@/components/terminal/terminalService";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";

export function focusTerminalZone(): void {
  appStore.set(focusZoneAtom, "terminal");
  // Base UI settles focus right after a menu closes; focusing in the same tick would lose to it.
  requestAnimationFrame(() => terminalService.focusActive());
}

/** For a menu closed by an outside press, which may have landed on nothing that takes the keyboard. */
export function focusTerminalIfUnfocused(trigger: Element | null): void {
  requestAnimationFrame(() => {
    const active = document.activeElement;
    if (!active || active === document.body || active === trigger) focusTerminalZone();
  });
}
