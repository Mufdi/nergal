import { appStore } from "@/stores/jotaiStore";
import { toastsAtom } from "@/stores/toast";

export function showLinkNotOpened(): void {
  // No description: the address comes from a file and can be long.
  appStore.set(toastsAtom, { type: "error", message: "Link not opened" });
}
