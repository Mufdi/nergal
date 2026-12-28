import type { ComponentProps } from "react";
import { open as openShell } from "@tauri-apps/plugin-shell";
import { showLinkNotOpened } from "@/lib/markdown/linkNotice";

/// Matches the fragment as written first and then decoded, as a browser does.
function findAnchor(root: ParentNode, fragment: string): Element | undefined {
  const anchors = Array.from(root.querySelectorAll("[id]"));
  const written = anchors.find((element) => element.id === fragment);
  if (written) return written;
  try {
    const decoded = decodeURIComponent(fragment);
    return anchors.find((element) => element.id === decoded);
  } catch {
    return undefined;
  }
}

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
        if (href?.startsWith("#")) {
          const view = e.currentTarget.closest("[data-markdown-view]");
          if (!view) return;
          const fragment = href.slice(1);
          const target = findAnchor(view, fragment);
          if (!target && !findAnchor(document, fragment)) return;
          // A native navigation would leave this view, and WebKitGTK clears the focus when it ends.
          e.preventDefault();
          target?.scrollIntoView({ block: "nearest" });
          return;
        }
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
