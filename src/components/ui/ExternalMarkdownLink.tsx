import type { ComponentProps } from "react";
import { openMarkdownHref } from "@/lib/markdown/openMarkdownHref";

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
        if (href) openMarkdownHref(href);
      }}
      // A middle click fires `auxclick`, not `click`, and would load the address over the app.
      onAuxClick={(e) => e.preventDefault()}
    />
  );
}
