import type { ComponentProps } from "react";
import { open as openShell } from "@tauri-apps/plugin-shell";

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
        if (!href || !/^(https?:\/\/|mailto:|tel:)/i.test(href)) return;
        openShell(href).catch((err) => console.error("[markdown] open link failed:", err));
      }}
    />
  );
}
