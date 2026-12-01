import type { VaultRow } from "./linear";

/// No `data-issue-id`: every Linear verb resolves its target from that
/// attribute, so a vault row can never be the target of one.
export function vaultRowAttributes(row: VaultRow): Record<string, string> {
  return {
    "data-vault-issue-id": row.id,
    "data-nav-item": "",
  };
}
