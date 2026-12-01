import type { VaultRow } from "./linear";

/// No `data-issue-id`: every Linear verb resolves its target from that
/// attribute, so a vault row can never be the target of one.
export function vaultRowAttributes(row: VaultRow): Record<string, string> {
  return {
    "data-vault-issue-id": row.id,
    "data-nav-item": "",
  };
}

export interface VaultRowVerbInput {
  code: string;
  mods: { ctrl: boolean; alt: boolean; meta: boolean; shift: boolean };
  inField: boolean;
  zoneActive: boolean;
  selectedVaultId: string | null;
}

export function resolveVaultRowVerb(
  input: VaultRowVerbInput,
): { action: "open-tab" | "open-in-obsidian"; id: string } | null {
  const { code, mods, inField, zoneActive, selectedVaultId } = input;
  if (!selectedVaultId || inField || !zoneActive) return null;
  if (mods.ctrl || mods.alt || mods.meta || mods.shift) return null;
  if (code === "KeyT") return { action: "open-tab", id: selectedVaultId };
  if (code === "KeyO") return { action: "open-in-obsidian", id: selectedVaultId };
  return null;
}
