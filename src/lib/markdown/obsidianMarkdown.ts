import { useAtomValue } from "jotai";
import { defaultUrlTransform } from "react-markdown";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { remarkObsidianLinks, type RemarkObsidianOptions } from "./remarkObsidianLinks";

export { isObsidianHref, openObsidianHref } from "./obsidianHref";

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
