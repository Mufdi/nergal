import { open as openShell } from "@tauri-apps/plugin-shell";
import { showLinkNotOpened } from "./linkNotice";
import { isObsidianHref, openObsidianHref } from "./obsidianMarkdown";

export function openMarkdownHref(href: string): void {
  if (/^(https?:\/\/|mailto:|tel:)/i.test(href)) {
    openShell(href).catch((err) => console.error("[markdown] open link failed:", err));
  } else if (isObsidianHref(href)) {
    openObsidianHref(href);
  } else if (/^(?!(javascript|data|file):)[a-z][a-z0-9+.-]*:/i.test(href)) {
    showLinkNotOpened();
  }
}
