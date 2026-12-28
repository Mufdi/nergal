import type { ComponentProps } from "react";
import { openMarkdownHref } from "@/lib/markdown/openMarkdownHref";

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
        if (href) openMarkdownHref(href);
      }}
      // A middle click fires `auxclick`, not `click`, and would load the address over the app.
      onAuxClick={(e) => e.preventDefault()}
    />
  );
}
