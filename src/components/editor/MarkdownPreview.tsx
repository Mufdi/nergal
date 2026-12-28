import { Component, useMemo, type ReactNode, type Ref } from "react";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { fenceFrontmatter, previewRefusal, type MarkdownMode } from "@/lib/markdownPreview";
import { withHint } from "@/lib/shortcutHint";

const MODES: { mode: MarkdownMode; label: string }[] = [
  { mode: "source", label: "Source" },
  { mode: "preview", label: "Preview" },
];

export function MarkdownModeStrip({
  active,
  onSelect,
  children,
}: {
  active: MarkdownMode;
  onSelect: (mode: MarkdownMode) => void;
  children?: ReactNode;
}) {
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
      <div className="ml-auto flex shrink-0 items-center">{children}</div>
    </div>
  );
}

function PreviewNotice({ text }: { text: string }) {
  return (
    <div className="flex h-full items-center justify-center px-4 text-center">
      <p className="text-xs text-secondary-foreground">{text}</p>
    </div>
  );
}

// Deeply nested markdown overflows the stack, and without this the whole workspace is replaced.
class PreviewErrorBoundary extends Component<{ text: string; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidUpdate(previous: { text: string }) {
    if (this.state.failed && previous.text !== this.props.text) this.setState({ failed: false });
  }

  render() {
    return this.state.failed ? <PreviewNotice text="This file could not be previewed." /> : this.props.children;
  }
}

export function MarkdownPreview({
  text,
  ref,
  translation,
}: {
  text: string;
  ref: Ref<HTMLDivElement>;
  translation?: ReadonlyMap<string, string>;
}) {
  // Saves and notices re-render the editor; a new element would reset an image the user revealed.
  const content = useMemo(() => {
    const refusal = previewRefusal(text);
    return refusal ? (
      <PreviewNotice text={refusal} />
    ) : (
      <MarkdownView content={fenceFrontmatter(text)} translation={translation} gateRemoteImages />
    );
  }, [text, translation]);
  return (
    <div
      ref={ref}
      tabIndex={-1}
      data-scrollable
      className="absolute inset-0 overflow-auto bg-card outline-none"
    >
      <PreviewErrorBoundary text={text}>{content}</PreviewErrorBoundary>
    </div>
  );
}
