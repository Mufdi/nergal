import { useAtomValue } from "jotai";
import { defaultUrlTransform } from "react-markdown";
import { invoke } from "@/lib/tauri";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { showLinkNotOpened } from "./linkNotice";
import { remarkObsidianLinks, type RemarkObsidianOptions } from "./remarkObsidianLinks";

// react-markdown's default URL filter empties every scheme outside its short list, and a click on an
// empty href reloads the webview. These two keep theirs so a click can open the note or say why not.
export function obsidianUrlTransform(uri: string): string {
  if (/^(obsidian|nergal):\/\//i.test(uri)) return uri;
  return defaultUrlTransform(uri);
}

export function useObsidianRemarkOptions(): RemarkObsidianOptions {
  const cfg = useAtomValue(obsidianConfigAtom);
  if (!cfg?.vault_root || !cfg.render_wikilinks) {
    return { enabled: false };
  }
  const vaultName =
    cfg.vault_name?.trim() ||
    cfg.vault_root.split("/").filter(Boolean).pop() ||
    null;
  return { enabled: true, vaultName };
}

export function useObsidianRemarkPlugin(): [typeof remarkObsidianLinks, RemarkObsidianOptions] {
  const opts = useObsidianRemarkOptions();
  return [remarkObsidianLinks, opts];
}

export function isObsidianHref(href: string | undefined | null): boolean {
  return typeof href === "string" && /^obsidian:\/\//i.test(href);
}

// Routed through the backend instead of tauri-plugin-shell's open() because
// the latter has a hardcoded scheme regex that rejects obsidian:// by
// default. The backend only dispatches an Obsidian open of a note.
export function openObsidianHref(href: string): void {
  invoke("obsidian_open_uri", { uri: href }).catch((err) => {
    console.warn("[obsidian] open_uri failed:", err);
    showLinkNotOpened();
  });
}
