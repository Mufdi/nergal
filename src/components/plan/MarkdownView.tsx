import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { ComponentPropsWithoutRef } from "react";
import { memo, useCallback, useEffect, useState } from "react";
import { useAtomValue } from "jotai";
import { invoke } from "@/lib/tauri";
import { readingMarkdownAtom } from "@/stores/readingMode";
import { MARKDOWN_CONTAINER_CLASS, markdownWidthClass } from "./readingWidth";
import { ReadingTable } from "./ReadingTable";
import { CodeBlock, MarkdownCode } from "./markdownElements";
import { cn } from "@/lib/utils";
import { remarkTranslation } from "@/lib/markdown/translation";
import { remarkSourceLines } from "@/lib/markdown/sourceLines";
import { useObsidianRemarkPlugin, isObsidianHref, openObsidianHref, obsidianUrlTransform } from "@/lib/markdown/obsidianMarkdown";
import { Tooltip, TooltipProvider, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import { ExternalMarkdownLink } from "@/components/ui/ExternalMarkdownLink";

interface MarkdownViewProps {
  content: string;
  /// When set, obsidian:// wikilinks navigate in-place via this callback
  /// (unless Ctrl/Cmd is held → open in Obsidian). Other consumers omit it and
  /// keep the default open-in-Obsidian behavior.
  onWikilinkNavigate?: (href: string) => void;
  /// When true, remote <img> tags are replaced with a click-to-load placeholder.
  /// Prevents tracking pixels and SSRF from untrusted multi-writer content (e.g.
  /// Linear issue descriptions and comments). Default false.
  gateRemoteImages?: boolean;
  /// When true, `uploads.linear.app` images (pasted inline into Linear issue
  /// descriptions/comments) are fetched through the authenticated backend proxy
  /// and rendered inline — a bare <img src> to that CDN 401s. First-party CDN,
  /// so these auto-load; every other remote host still obeys `gateRemoteImages`.
  linearAssets?: boolean;
  /// When true, links show as their text: a model wrote them, and an address can carry data out.
  plainLinks?: boolean;
  translation?: ReadonlyMap<string, string>;
}

function isLinearUpload(src?: string): boolean {
  if (!src) return false;
  try {
    const u = new URL(src);
    return u.protocol === "https:" && u.hostname === "uploads.linear.app";
  } catch {
    return false;
  }
}

/// Fetches an authenticated `uploads.linear.app` image via the backend proxy
/// (`linear_fetch_image` → base64 data URL) and renders it inline. Auto-loads:
/// the URL came from the user's own workspace and the CDN is first-party.
function LinearProxyImage({ src, alt }: { src?: string; alt?: string }) {
  const [dataUrl, setDataUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!src) return;
    let cancelled = false;
    invoke<string>("linear_fetch_image", { url: src })
      .then((d) => {
        if (!cancelled) setDataUrl(d);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [src]);

  if (failed) {
    return (
      <span className="inline-flex items-center gap-1 rounded border border-border/50 bg-secondary/40 px-2 py-0.5 text-[10px] text-muted-foreground">
        [image unavailable{alt ? `: ${alt}` : ""}]
      </span>
    );
  }
  if (!dataUrl) {
    return (
      <span className="inline-flex items-center gap-1 rounded border border-border/50 bg-secondary/40 px-2 py-0.5 text-[10px] text-muted-foreground">
        [loading image…]
      </span>
    );
  }
  return <img src={dataUrl} alt={alt} className="max-w-full rounded" />;
}

/// Lazy image placeholder shown when gateRemoteImages=true. Loads the real src
/// only on explicit user click — no auto-fetch on render.
function GatedImage({ src, alt }: { src?: string; alt?: string }) {
  const [revealed, setRevealed] = useState<"pointer" | "keyboard" | null>(null);
  const takeFocus = useCallback((element: HTMLSpanElement | null) => element?.focus({ preventScroll: true }), []);
  if (revealed && src) {
    const image = <img src={src} alt={alt} className="max-w-full rounded" />;
    if (revealed === "pointer") return image;
    // The placeholder had the focus and is gone; the padding keeps the inset ring clear of the image.
    return (
      <span ref={takeFocus} tabIndex={-1} data-markdown-image className="inline-block max-w-full rounded p-0.5">
        {image}
      </span>
    );
  }
  return (
    <TooltipProvider delay={0}>
      <Tooltip>
        <TooltipTrigger
          render={
            <button
              type="button"
              data-markdown-placeholder
              onClick={(e) => {
                // Inside a link, the click would also open the link.
                e.preventDefault();
                e.stopPropagation();
                setRevealed(e.detail === 0 ? "keyboard" : "pointer");
              }}
              className="inline-flex items-center gap-1 rounded border border-border/50 bg-secondary/40 px-2 py-0.5 text-[10px] text-muted-foreground hover:bg-secondary/70 hover:text-foreground transition-colors"
            />
          }
        >
          [image{alt ? `: ${alt}` : ""} — click to load]
        </TooltipTrigger>
        <TooltipContent className="max-w-md break-all">{src ?? "image"}</TooltipContent>
      </Tooltip>
    </TooltipProvider>
  );
}

// The element renderers are inline, so each render remounts the links and drops the focus.
const MarkdownBody = memo(function MarkdownBody({
  content,
  onWikilinkNavigate,
  gateRemoteImages,
  linearAssets,
  plainLinks,
  translation,
}: Required<Pick<MarkdownViewProps, "content" | "gateRemoteImages" | "linearAssets" | "plainLinks">> &
  Pick<MarkdownViewProps, "onWikilinkNavigate" | "translation">) {
  const obsidianPlugin = useObsidianRemarkPlugin();
  return (
    <Markdown
      remarkPlugins={[
        remarkGfm,
        obsidianPlugin,
        remarkSourceLines,
        ...(translation
          ? [[remarkTranslation, translation] as [typeof remarkTranslation, ReadonlyMap<string, string>]]
          : []),
      ]}
      urlTransform={obsidianUrlTransform}
      components={{
        h1: (props: ComponentPropsWithoutRef<"h1">) => (
          <h1 className="mb-2 mt-4 border-b border-border pb-1 text-lg font-semibold text-text" {...props} />
        ),
        h2: (props: ComponentPropsWithoutRef<"h2">) => (
          <h2 className="mb-2 mt-3 text-base font-semibold text-text" {...props} />
        ),
        h3: (props: ComponentPropsWithoutRef<"h3">) => (
          <h3 className="mb-1 mt-2 text-sm font-semibold text-text" {...props} />
        ),
        h4: (props: ComponentPropsWithoutRef<"h4">) => (
          <h4 className="mb-1 mt-2 text-xs font-semibold text-foreground" {...props} />
        ),
        h5: (props: ComponentPropsWithoutRef<"h5">) => (
          <h5 className="mb-1 mt-2 text-xs font-semibold text-foreground" {...props} />
        ),
        h6: (props: ComponentPropsWithoutRef<"h6">) => (
          <h6 className="mb-1 mt-2 text-xs font-semibold text-secondary-foreground" {...props} />
        ),
        p: (props: ComponentPropsWithoutRef<"p">) => (
          <p className="mb-2 leading-relaxed text-text" {...props} />
        ),
        ul: ({ className, ...props }: ComponentPropsWithoutRef<"ul">) => (
          <ul className={cn("mb-2 ml-4 list-disc text-text", className)} {...props} />
        ),
        ol: ({ className, ...props }: ComponentPropsWithoutRef<"ol">) => (
          <ol className={cn("mb-2 ml-4 list-decimal text-text", className)} {...props} />
        ),
        li: ({ className, ...props }: ComponentPropsWithoutRef<"li">) => (
          <li className={cn("mb-0.5 text-text [&.task-list-item]:list-none", className)} {...props} />
        ),
        code: MarkdownCode,
        pre: CodeBlock,
        a: ({ href, children, ...props }: ComponentPropsWithoutRef<"a">) => {
          if (plainLinks) return <span>{children}</span>;
          if (isObsidianHref(href)) {
            return (
              <a
                onClick={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  if (onWikilinkNavigate && !(e.metaKey || e.ctrlKey)) {
                    onWikilinkNavigate(href!);
                  } else {
                    openObsidianHref(href!);
                  }
                }}
                onAuxClick={(e) => e.preventDefault()}
                className="text-accent underline cursor-pointer"
                role="link"
                tabIndex={0}
              >
                {children}
              </a>
            );
          }
          return (
            <ExternalMarkdownLink {...props} href={href} className="text-accent underline">
              {children}
            </ExternalMarkdownLink>
          );
        },
        blockquote: (props: ComponentPropsWithoutRef<"blockquote">) => (
          <blockquote className="my-2 border-l-2 border-accent pl-3 text-secondary-foreground" {...props} />
        ),
        table: (props: ComponentPropsWithoutRef<"table">) => (
          <ReadingTable {...props} />
        ),
        th: (props: ComponentPropsWithoutRef<"th">) => (
          <th className="border border-border bg-secondary px-2 py-1 text-left font-medium [overflow-wrap:anywhere]" {...props} />
        ),
        td: (props: ComponentPropsWithoutRef<"td">) => (
          <td className="border border-border px-2 py-1 [overflow-wrap:anywhere]" {...props} />
        ),
        ...(gateRemoteImages || linearAssets
          ? {
              img: ({ src, alt }: ComponentPropsWithoutRef<"img">) =>
                linearAssets && isLinearUpload(src) ? (
                  <LinearProxyImage src={src} alt={alt} />
                ) : gateRemoteImages ? (
                  <GatedImage src={src} alt={alt} />
                ) : (
                  <img src={src} alt={alt} className="max-w-full rounded" />
                ),
            }
          : {}),
      }}
    >
      {content}
    </Markdown>
  );
});

export function MarkdownView({ content, onWikilinkNavigate, gateRemoteImages = false, linearAssets = false, plainLinks = false, translation }: MarkdownViewProps) {
  const reading = useAtomValue(readingMarkdownAtom);
  return (
    <div className={MARKDOWN_CONTAINER_CLASS} data-markdown-view>
      <div className={`prose-invert ${markdownWidthClass(reading)} px-4 py-3 text-[12px] text-text [overflow-wrap:anywhere]`}>
        <MarkdownBody
          content={content}
          onWikilinkNavigate={onWikilinkNavigate}
          gateRemoteImages={gateRemoteImages}
          linearAssets={linearAssets}
          plainLinks={plainLinks}
          translation={translation}
        />
      </div>
    </div>
  );
}
