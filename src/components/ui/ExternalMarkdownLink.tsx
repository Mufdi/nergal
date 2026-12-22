import type { ComponentProps } from "react";
import { open as openShell } from "@tauri-apps/plugin-shell";

export function ExternalMarkdownLink({
  node,
  href,
  ...props
}: ComponentProps<"a"> & { node?: unknown }) {
  return (
    <a
      {...props}
      href={href}
      className="text-primary hover:underline"
      onClick={(e) => {
        e.preventDefault();
        if (!href || !/^https?:\/\//i.test(href)) return;
        openShell(href).catch((err) => console.error("[markdown] open link failed:", err));
      }}
    />
  );
}
