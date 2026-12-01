export interface VaultToggleInput {
  code: string;
  mods: { ctrl: boolean; alt: boolean; meta: boolean; shift: boolean };
  inField: boolean;
  inLinearZone: boolean;
}

export function resolveVaultToggle(input: VaultToggleInput): boolean {
  const { code, mods, inField, inLinearZone } = input;
  if (code !== "KeyV") return false;
  if (mods.ctrl || mods.alt || mods.meta || mods.shift) return false;
  return !inField && inLinearZone;
}

export function panelListKeysActive(input: {
  zenOpen: boolean;
  detailOpen: boolean;
  vaultDetailOpen: boolean;
}): boolean {
  return !input.zenOpen && !input.detailOpen && !input.vaultDetailOpen;
}

/// The vault detail mounts inside the linear zone, so the Linear verb
/// listener must stand down while it is open.
export function linearVerbsBlocked(input: { vaultDetailOpen: boolean }): boolean {
  return input.vaultDetailOpen;
}
