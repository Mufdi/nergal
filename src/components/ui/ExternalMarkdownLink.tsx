import type { ComponentProps } from "react";
import { open as openShell } from "@tauri-apps/plugin-shell";
import { showLinkNotOpened } from "@/lib/markdown/linkNotice";

export function ExternalMarkdownLink({
  node,
  href,
  className = "text-primary hover:underline",
  ...props
}: ComponentProps<"a"> & { node?: unknown }) {
  return (
    <a
      {...props}
      href={href}
      className={className}
      onClick={(e) => {
        if (href?.startsWith("#")) return;
        e.preventDefault();
        if (!href) return;
        if (/^(https?:\/\/|mailto:|tel:)/i.test(href)) {
          openShell(href).catch((err) => console.error("[markdown] open link failed:", err));
        } else if (/^(?!(javascript|data|file):)[a-z][a-z0-9+.-]*:/i.test(href)) {
          showLinkNotOpened();
        }
      }}
      // A middle click fires `auxclick`, not `click`, and would load the address over the app.
      onAuxClick={(e) => e.preventDefault()}
    />
  );
}
