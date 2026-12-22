import { invoke } from "@/lib/tauri";
import { LOCKED_SHORTCUT_IDS, canonicalKeys, validateCombo } from "@/lib/keymap";
import { configAtom, configBaselineAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { applyKeymapOverrides, shortcutRegistryAtom } from "@/stores/shortcuts";
import { refuse } from "./refuse";
import type { CtlHandlers } from "./runRequest";

const REASON_BY_KIND = {
  invalid: "keymap_invalid",
  reserved: "keymap_reserved",
  collision: "keymap_collision",
} as const;

function overrides(): Record<string, string> {
  return appStore.get(configBaselineAtom).keymap_overrides ?? {};
}

function resolvedWith(overridesMap: Record<string, string>) {
  return applyKeymapOverrides(appStore.get(shortcutRegistryAtom), overridesMap);
}

function defaultOf(id: string): string | undefined {
  return appStore.get(shortcutRegistryAtom).find((a) => a.id === id)?.keys;
}

function requireKnown(args: Record<string, unknown>): string {
  const id = String(args.action ?? "");
  if (defaultOf(id) === undefined) {
    throw refuse("unknown_shortcut", `unknown shortcut "${id}"; run keymap.list for the ids`);
  }
  return id;
}

// Built from the saved baseline and applied to the draft per action, so an unsaved
// Settings edit is neither persisted by an agent nor lost.
async function saveOverrides(
  next: Record<string, string>,
  patchDraft: (draft: Record<string, string>) => Record<string, string>,
): Promise<void> {
  await invoke("save_config", { config: { keymap_overrides: next } });
  appStore.set(configBaselineAtom, (prev) => ({ ...prev, keymap_overrides: next }));
  appStore.set(configAtom, (prev) => ({ ...prev, keymap_overrides: patchDraft({ ...(prev.keymap_overrides ?? {}) }) }));
}

function setOrDelete(map: Record<string, string>, id: string, keys: string | undefined): Record<string, string> {
  if (keys === undefined) delete map[id];
  else map[id] = keys;
  return map;
}

export const keymapHandlers: CtlHandlers = {
  "keymap.list": () => {
    const current = overrides();
    return {
      shortcuts: resolvedWith(current).map((a) => {
        const locked = LOCKED_SHORTCUT_IDS.has(a.id);
        const overridden = !locked && current[a.id] !== undefined && current[a.id] !== defaultOf(a.id);
        return { id: a.id, label: a.label, keys: a.keys, default_keys: defaultOf(a.id) ?? a.keys, locked, overridden };
      }),
    };
  },
  "keymap.set": async (args) => {
    const id = requireKnown(args);
    if (LOCKED_SHORTCUT_IDS.has(id)) {
      throw refuse("keymap_locked", `shortcut "${id}" is structural and cannot be rebound`);
    }
    const raw = String(args.keys ?? "");
    const keys = canonicalKeys(raw);
    if (keys === null) {
      throw refuse("keymap_invalid", `"${raw}" is not a bindable combo. Use e.g. ctrl+alt+y or leader g`);
    }
    // Checked against the saved keymap (what the write lands on) and the unsaved draft,
    // so neither a later Save nor a Cancel leaves two actions on one combo.
    for (const map of [overrides(), appStore.get(configAtom).keymap_overrides ?? {}]) {
      const effective = resolvedWith(map).map((a) => ({ id: a.id, keys: a.keys }));
      const verdict = validateCombo(keys, id, effective);
      if (!verdict.ok) {
        throw refuse(REASON_BY_KIND[verdict.kind ?? "invalid"], verdict.reason ?? "Invalid combo");
      }
    }
    const def = defaultOf(id);
    const stored = def !== undefined && (canonicalKeys(def) ?? def) === keys ? undefined : keys;
    const next = setOrDelete({ ...overrides() }, id, stored);
    await saveOverrides(next, (draft) => setOrDelete(draft, id, stored));
    return { action: id, keys, overridden: id in next };
  },
  "keymap.reset": async (args) => {
    const id = requireKnown(args);
    const next = setOrDelete({ ...overrides() }, id, undefined);
    await saveOverrides(next, (draft) => setOrDelete(draft, id, undefined));
    return { action: id, keys: defaultOf(id) };
  },
  "keymap.reset-all": async () => {
    await saveOverrides({}, () => ({}));
    return { reset: true };
  },
};
