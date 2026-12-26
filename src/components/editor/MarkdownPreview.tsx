import { useMemo, type Ref } from "react";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { fenceFrontmatter, PREVIEW_LIMIT, type MarkdownMode } from "@/lib/markdownPreview";
import { withHint } from "@/lib/shortcutHint";

const MODES: { mode: MarkdownMode; label: string }[] = [
  { mode: "source", label: "Source" },
  { mode: "preview", label: "Preview" },
];

export function MarkdownModeStrip({ active, onSelect }: { active: MarkdownMode; onSelect: (mode: MarkdownMode) => void }) {
  const { hint } = useShortcutHints();
  const toggleHint = hint("toggle-markdown-preview");
  return (
    <div className="flex shrink-0 items-center gap-1 border-b border-border/50 px-2 py-1.5">
      {MODES.map(({ mode, label }) => (
        <Tooltip key={mode}>
          <TooltipTrigger
            render={
              <button
                type="button"
                onClick={() => onSelect(mode)}
                className={`flex shrink-0 items-center rounded-full px-2.5 py-0.5 text-[11px] whitespace-nowrap transition-colors ${
                  active === mode
                    ? "bg-secondary text-foreground"
                    : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground/80"
                }`}
                aria-pressed={active === mode}
              />
            }
          >
            {label}
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">
            {withHint(label, toggleHint)}
          </TooltipContent>
        </Tooltip>
      ))}
    </div>
  );
}

export function MarkdownPreview({ text, ref }: { text: string; ref: Ref<HTMLDivElement> }) {
  // Saves and notices re-render the editor; a new element would reset an image the user revealed.
  const content = useMemo(
    () =>
      text.length > PREVIEW_LIMIT ? (
        <p className="px-4 py-3 text-xs text-muted-foreground">This file is too large to preview (over 256 KB).</p>
      ) : (
        <MarkdownView content={fenceFrontmatter(text)} gateRemoteImages />
      ),
    [text],
  );
  return (
    <div
      ref={ref}
      tabIndex={-1}
      data-scrollable
      className="absolute inset-0 overflow-auto bg-card focus:outline-none focus:ring-2 focus:ring-inset focus:ring-ring"
    >
      {content}
    </div>
  );
}
