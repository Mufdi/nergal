import { memo, useLayoutEffect, useRef, useState, type FocusEvent } from "react";
import { useSetAtom } from "jotai";
import { MarkdownErrorBoundary } from "@/components/plan/MarkdownErrorBoundary";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { GUIDE_BUTTON } from "@/components/git/PrGuideSection";
import { refusePrDescriptionAtom, type PrDescriptionState } from "@/stores/prGuide";

const LIMIT = "calc(240px * var(--panel-text-scale, 1))";
// The author can write text that looks like the notices and marks of Nergal.
const AUTHOR_LABEL = "Description by the author";
const TOO_COMPLEX = <span className="block px-3 py-2 text-foreground">This description is too complex to show.</span>;

interface PrGuideDescriptionProps {
  prKey: string;
  state: PrDescriptionState | undefined;
  translation: ReadonlyMap<string, string> | undefined;
  onRetry: () => void;
}

export function PrGuideDescription({ prKey, state, translation, onRetry }: PrGuideDescriptionProps) {
  const shown = state?.shown;
  const failed = !!state && state.failedFor !== null;
  return (
    <div role="group" aria-label={AUTHOR_LABEL} className="m-2 rounded border border-border">
      <div className="border-b border-border bg-secondary/40 px-3 py-1 text-[10px] text-muted-foreground">
        {AUTHOR_LABEL}
      </div>
      {failed && (
        <div className="flex flex-wrap items-center gap-2 px-3 py-1 text-foreground">
          <span role="alert">Could not load the description.</span>
          <button type="button" onClick={onRetry} className={GUIDE_BUTTON}>
            Retry
          </button>
        </div>
      )}
      {!shown && !failed && <span className="block px-3 py-1 text-muted-foreground">Loading the description…</span>}
      {shown?.cut && (
        <span className="block px-3 py-1 text-muted-foreground">
          The description is too long: only its start shows.
        </span>
      )}
      {shown &&
        (shown.refused ? (
          TOO_COMPLEX
        ) : shown.body.trim() === "" ? (
          <span className="block px-3 py-1 text-muted-foreground">No description.</span>
        ) : (
          <Body prKey={prKey} text={shown.body} translation={translation} />
        ))}
    </div>
  );
}

interface BodyProps {
  prKey: string;
  text: string;
  translation: ReadonlyMap<string, string> | undefined;
}

const Body = memo(function Body({ prKey, text, translation }: BodyProps) {
  const refuse = useSetAtom(refusePrDescriptionAtom);
  const frameRef = useRef<HTMLDivElement>(null);
  const limitRef = useRef<HTMLDivElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const [tall, setTall] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const cut = tall && !expanded;

  useLayoutEffect(() => {
    const limit = limitRef.current;
    const content = contentRef.current;
    if (!limit || !content) return;
    const measure = () => {
      // A hidden panel reports zero; its last real size stays valid.
      if (content.offsetHeight > 0) setTall(content.offsetHeight > limit.offsetHeight);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(content);
    observer.observe(limit);
    return () => observer.disconnect();
  }, []);

  function showFocused(e: FocusEvent) {
    const frame = frameRef.current;
    if (cut && frame && e.target.getBoundingClientRect().bottom > frame.getBoundingClientRect().bottom) {
      setExpanded(true);
    }
  }

  function showLess() {
    const start = frameRef.current?.closest("[role=group]");
    const scroller = start?.closest("[data-scrollable]");
    // Else the scroll position stays, and the shorter text leaves the reader far down in the code.
    if (start && scroller && start.getBoundingClientRect().top < scroller.getBoundingClientRect().top) {
      start.scrollIntoView({ behavior: "instant", block: "start" });
    }
    setExpanded(false);
  }

  return (
    <div className="relative">
      <div ref={limitRef} aria-hidden className="pointer-events-none absolute w-0" style={{ height: LIMIT }} />
      {/* Clipped, not hidden: a hidden overflow still scrolls to a link that takes the focus. */}
      <div
        ref={frameRef}
        onFocus={showFocused}
        className={cut ? "overflow-clip" : undefined}
        style={cut ? { maxHeight: LIMIT } : undefined}
      >
        <div ref={contentRef} className="flow-root">
          <MarkdownErrorBoundary text={text} fallback={TOO_COMPLEX} onError={(body) => refuse({ key: prKey, body })}>
            <MarkdownView content={text} translation={translation} gateRemoteImages />
          </MarkdownErrorBoundary>
        </div>
      </div>
      {tall && (
        <div className="px-3 py-1">
          <button type="button" aria-expanded={expanded} onClick={expanded ? showLess : () => setExpanded(true)} className={GUIDE_BUTTON}>
            {expanded ? "Show less" : "Show more"}
          </button>
        </div>
      )}
    </div>
  );
});
