import { appStore } from "@/stores/jotaiStore";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { openObsidianHref } from "@/lib/markdown/obsidianMarkdown";
import { buildObsidianUri } from "@/lib/markdown/remarkObsidianLinks";

/// Resolved the same way the remark plugin does (kept in sync). Read live, not
/// captured, so the editor survives a vault reconfig without a remount.
function resolveVaultName(): string | null {
  const cfg = appStore.get(obsidianConfigAtom);
  if (!cfg?.vault_root) return null;
  return cfg.vault_name?.trim() || cfg.vault_root.split("/").filter(Boolean).pop() || null;
}

export function openVaultWikilink(note: string, heading?: string, block?: string): void {
  const vault = resolveVaultName();
  if (vault) openObsidianHref(buildObsidianUri(vault, note, heading, block));
}
