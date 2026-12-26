import { useAtomValue } from "jotai";
import { formatShortcut, shortcutKeys } from "@/lib/shortcutHint";
import { keymapOverridesAtom, shortcutRegistryAtom } from "@/stores/shortcuts";

export function useShortcutHints() {
  const registry = useAtomValue(shortcutRegistryAtom);
  const overrides = useAtomValue(keymapOverridesAtom);
  const keys = (actionId: string) => shortcutKeys(actionId, registry, overrides);
  const hint = (actionId: string) => {
    const bound = keys(actionId);
    return bound && formatShortcut(bound);
  };
  return { keys, hint };
}
