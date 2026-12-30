import { memo, useCallback, useEffect, useMemo, useRef } from "react";
import { ChevronRight, Square, SquareCheck } from "lucide-react";
import { CopyDiffButton, DiffStat } from "@/components/diff/DiffHeader";
import { DiffRow } from "@/components/diff/DiffRow";
import { Separator } from "@/components/diff/DiffRows";
import { withHiddenMarks } from "@/components/diff/HiddenChars";
import { MarkdownErrorBoundary } from "@/components/plan/MarkdownErrorBoundary";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { DiffChunk } from "@/lib/diffModel";
import { GUIDE_PAGE_SIZE, fileStates, pageOf, startsCollapsed, type Guide, type ShownSection } from "@/lib/prGuide";
import { keepWheelVertical } from "@/lib/wheelOverBar";

export const GUIDE_BUTTON = "flex h-6 shrink-0 items-center gap-1.5 rounded bg-secondary px-2 text-[10px] font-medium text-foreground/90 hover:bg-secondary/70";

export const GUIDE_BAR_HEIGHT = "calc(28px * var(--panel-text-scale, 1))";
const CHUNK_SCROLL_MARGIN = "calc(36px * var(--panel-text-scale, 1))";

interface ChunkActions {
  onSelect: (chunk: number) => void;
  onToggle: (chunk: number) => void;
  onOpen: (chunk: number) => void;
}

interface GuideSectionViewProps extends ChunkActions {
  guide: Guide;
  section: ShownSection;
  /// Null while the section is closed.
  active: number | null;
  collapsed: Record<number, boolean>;
  /// Null for a section that takes no mark.
  reviewed: boolean | null;
  onToggleReviewed: () => void;
  translation: ReadonlyMap<string, string> | undefined;
  staysInPlace: (arrivedAt: number) => boolean;
}

const Explanation = memo(function Explanation({
  text,
  translation,
}: {
  text: string;
  translation: ReadonlyMap<string, string> | undefined;
}) {
  return (
    <MarkdownErrorBoundary text={text} fallback={<span className="block px-3 py-2">{text}</span>}>
      <MarkdownView content={text} translation={translation} gateRemoteImages plainLinks />
    </MarkdownErrorBoundary>
  );
});

function ReviewedButton({ reviewed, onToggle }: { reviewed: boolean; onToggle: () => void }) {
  const Icon = reviewed ? SquareCheck : Square;
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            onClick={onToggle}
            aria-pressed={reviewed}
            className={`flex h-5 shrink-0 items-center gap-1 rounded px-1 text-[10px] transition-colors ${
              reviewed
                ? "bg-secondary text-foreground"
                : "text-muted-foreground hover:bg-secondary hover:text-foreground"
            }`}
          />
        }
      >
        <Icon size={11} aria-hidden />
        Reviewed
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">
        {reviewed ? "Remove the reviewed mark" : "Mark as reviewed"} (V on the open section)
      </TooltipContent>
    </Tooltip>
  );
}

export function GuideSectionView({
  guide,
  section,
  active,
  collapsed,
  reviewed,
  onToggleReviewed,
  translation,
  staysInPlace,
  ...actions
}: GuideSectionViewProps) {
  const open = active !== null;
  const page = open ? pageOf(section, active) : null;
  const atStart = page ? startsCollapsed(guide, page.chunks) : null;
  const total = section.chunks.length;
  const written = section.kind === "model";
  const title = (written && translation?.get(section.title)) || section.title;
  const parts = useMemo(
    () => guide.parts.filter((part) => section.files.includes(part.ownFile)),
    [guide.parts, section.files],
  );
  const states = useMemo(() => new Map(parts.map((part) => [part.ownFile, fileStates(part)])), [parts]);

  return (
    <div role="region" aria-label={title} className={`mx-2 my-3 overflow-hidden rounded-md border ${open ? "border-primary/40" : "border-border"}`}>
      <div className="flex items-start gap-1 border-b border-border/50 bg-secondary/30 px-3 py-1.5">
        {total === 0 ? (
          <span className="min-w-0 flex-1 text-[12px] font-medium text-foreground/90 [overflow-wrap:anywhere]">{withHiddenMarks(title)}</span>
        ) : (
          <button
            type="button"
            aria-expanded={open}
            onClick={() => actions.onSelect(section.chunks[0])}
            className="flex min-w-0 flex-1 items-center gap-1 rounded text-left text-[12px] font-medium text-foreground/90 hover:bg-secondary/50"
          >
            <ChevronRight size={10} className={`shrink-0 transition-transform ${open ? "rotate-90" : ""}`} />
            <span className="min-w-0 [overflow-wrap:anywhere]">{withHiddenMarks(title)}</span>
          </button>
        )}
        {written && (
          <span className="flex h-5 shrink-0 items-center text-[10px] text-muted-foreground">AI</span>
        )}
        {reviewed !== null && <ReviewedButton reviewed={reviewed} onToggle={onToggleReviewed} />}
        <CopyDiffButton sections={parts} keys="Shift+C on the open section" />
      </div>
      {section.explanation && (
        <Explanation text={section.explanation} translation={written ? translation : undefined} />
      )}
      <div className="flex flex-wrap items-center gap-x-2 px-3 pb-2 pt-1 font-mono text-[10px]">
        {section.files.map((file) => (
          <span key={file} className="text-muted-foreground [overflow-wrap:anywhere]">
            {withHiddenMarks(file)}
            {states.get(file)?.map((state) => (
              <span key={state} className="ml-1 rounded bg-secondary px-1 text-foreground">{withHiddenMarks(state)}</span>
            ))}
          </span>
        ))}
        <DiffStat adds={section.adds} removes={section.removes} />
      </div>
      {page && total > GUIDE_PAGE_SIZE && (
        <div className="flex flex-wrap items-center gap-2 px-3 pb-2">
          <span className="text-muted-foreground">
            Chunks {page.start + 1} to {page.start + page.chunks.length} of {total}
          </span>
          {page.start > 0 && (
            <button type="button" onClick={() => actions.onSelect(section.chunks[page.start - GUIDE_PAGE_SIZE])} className={GUIDE_BUTTON}>
              Previous chunks
            </button>
          )}
          {page.start + GUIDE_PAGE_SIZE < total && (
            <button type="button" onClick={() => actions.onSelect(section.chunks[page.start + GUIDE_PAGE_SIZE])} className={GUIDE_BUTTON}>
              Next chunks
            </button>
          )}
        </div>
      )}
      {page?.chunks.map((n, i) => {
        const hunk = guide.hunks[n - 1];
        const previous = i > 0 ? guide.hunks[page.chunks[i - 1] - 1] : null;
        return (
          <GuideChunk
            key={n}
            number={n}
            hunk={hunk}
            showFile={previous?.ownFile !== hunk.ownFile}
            active={n === active}
            first={n === guide.order[0]}
            arrivedAt={guide.arrivedAt}
            staysInPlace={staysInPlace}
            collapsed={collapsed[n] ?? atStart?.has(n) ?? false}
            mark={
              guide.notRead.has(n)
                ? "not read by the model"
                : guide.partlyRead.has(n) ? "partly read by the model" : null
            }
            {...actions}
          />
        );
      })}
    </div>
  );
}

interface GuideChunkProps extends ChunkActions {
  number: number;
  hunk: DiffChunk;
  showFile: boolean;
  active: boolean;
  first: boolean;
  arrivedAt: number;
  staysInPlace: (arrivedAt: number) => boolean;
  collapsed: boolean;
  mark: string | null;
}

const GuideChunk = memo(function GuideChunk({
  number,
  hunk,
  showFile,
  active,
  first,
  arrivedAt,
  staysInPlace,
  collapsed,
  mark,
  onSelect,
  onToggle,
  onOpen,
}: GuideChunkProps) {
  const headerRef = useRef<HTMLDivElement>(null);
  const clickedRef = useRef(false);
  useEffect(() => {
    const clicked = clickedRef.current;
    clickedRef.current = false;
    if (!active) return;
    if (first && staysInPlace(arrivedAt)) return;
    // Centering a clicked chunk would move it away from the pointer.
    headerRef.current?.scrollIntoView({ behavior: "smooth", block: clicked || first ? "nearest" : "center" });
  }, [active, first, arrivedAt, staysInPlace]);

  const select = useCallback(() => {
    clickedRef.current = !active;
    onSelect(number);
  }, [active, number, onSelect]);

  return (
    <>
      {showFile && (
        <div className="border-t border-border/30 px-3 py-1 font-mono text-[11px] text-foreground/85 [overflow-wrap:anywhere]">
          {withHiddenMarks(hunk.ownFile)}
        </div>
      )}
      <div role="group" aria-label={`Chunk ${number}`} aria-current={active ? "true" : undefined} className="font-mono">
        <div ref={headerRef} style={{ scrollMarginTop: CHUNK_SCROLL_MARGIN, scrollMarginBottom: "8px" }}>
          <Separator
            chunk={hunk}
            active={active}
            collapsed={collapsed}
            onSelect={select}
            onToggle={() => onToggle(number)}
            slot={() => (
              <span className={`flex shrink-0 items-center gap-1 font-sans text-[10px] ${collapsed ? "" : "ml-auto"}`}>
                {mark && <span className="rounded bg-yellow-500/20 px-1 text-foreground">{mark}</span>}
                <Tooltip>
                  <TooltipTrigger
                    render={
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpen(number);
                        }}
                        className="rounded px-1 text-muted-foreground hover:bg-secondary hover:text-foreground"
                      />
                    }
                  >
                    Open in Diff
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="text-[10px]">Open this chunk in the Diff view{active && " (G)"}</TooltipContent>
                </Tooltip>
              </span>
            )}
          />
        </div>
        {!collapsed && (
          <div
            ref={keepWheelVertical}
            className={`overflow-x-auto border-l-2 text-[11px] leading-[18px] ${active ? "border-l-primary" : "border-l-transparent"}`}
            style={{ tabSize: 4 }}>
            <div className="w-max min-w-full">
              {hunk.body.map((line, i) => <DiffRow key={i} chunk={hunk} row={{ kind: "line", line }} />)}
            </div>
          </div>
        )}
      </div>
    </>
  );
});
