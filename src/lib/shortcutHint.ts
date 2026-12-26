import { applyKeymapOverrides, chordContinuation, formatKeyParts } from "@/lib/keymap";

type Binding = { id: string; keys: string };

/// The effective binding in `keys` notation, one entry per key press: a leader chord is
/// [leader, continuation]. Null when the action has no binding.
export function shortcutKeys(
  actionId: string,
  registry: ReadonlyArray<Binding>,
  overrides: Record<string, string>,
): string[] | null {
  const effective = applyKeymapOverrides(registry, overrides);
  const keys = effective.find((a) => a.id === actionId)?.keys;
  if (!keys) return null;
  const continuation = chordContinuation(keys);
  if (continuation === null) return [keys];
  const leader = effective.find((a) => a.id === "leader")?.keys;
  return leader ? [leader, continuation] : null;
}

export function formatShortcut(keys: string[]): string {
  return keys.map((k) => formatKeyParts(k).join("+")).join(" ");
}

export function shortcutHint(
  actionId: string,
  registry: ReadonlyArray<Binding>,
  overrides: Record<string, string>,
): string | null {
  const keys = shortcutKeys(actionId, registry, overrides);
  return keys && formatShortcut(keys);
}

export function withHint(label: string, hint: string | null): string {
  return hint ? `${label} (${hint})` : label;
}
