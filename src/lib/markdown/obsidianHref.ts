import { invoke } from "@/lib/tauri";
import { showLinkNotOpened } from "./linkNotice";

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
