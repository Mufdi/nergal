import { memo, useCallback, useEffect, useRef } from "react";
import { useSetAtom } from "jotai";
import { ChevronRight } from "lucide-react";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { DiffRow } from "@/components/diff/DiffRow";
import { PulseDots } from "@/components/ui/PulseDots";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import type { Hunk } from "@/lib/prDiff";
import {
  GUIDE_PAGE_SIZE,
  pageOf,
  readInFull,
  sectionIndexOf,
  startsCollapsed,
  type Guide,
  type ShownSection,
} from "@/lib/prGuide";
import {
  cancelPrGuideAtom,
  selectGuideChunkAtom,
  toggleGuideChunkAtom,
  writePrGuideAtom,
  type PrGuideEntry,
  type PrGuideError,
} from "@/stores/prGuide";
import { settingsOpenAtom, settingsSectionRequestAtom } from "@/stores/config";

const ERROR_WORDS: Record<string, string> = {
  off: "AI summaries are off.",
  project_off: "AI summaries are disabled for this project.",
  needs_tool_free: "The guide needs Claude Code or an API key.",
  not_configured: "The AI summaries model is not set up.",
  bad_answer: "The model did not return a usable guide.",
  empty: "This pull request has no text changes to explain.",
  too_large: "This pull request is too large for a guide.",
  timeout: "The model took too long. Try again.",
  moved: "The pull request changed while Nergal read it. Try again.",
  busy: "Other AI summaries are running. Try again.",
};

const SETTINGS_CODES = new Set(["off", "project_off", "needs_tool_free", "not_configured"]);

const BUTTON = "flex h-6 shrink-0 items-center gap-1.5 rounded bg-secondary px-2 text-[10px] font-medium text-foreground/90 hover:bg-secondary/70";

interface PrGuideProps {
  prKey: string;
  workspaceId: string;
  prNumber: number;
  entry: PrGuideEntry | undefined;
  running: boolean;
  error: PrGuideError | undefined;
  earlier: boolean;
  onOpenInDiff: (chunk: number) => void;
}

export function PrGuide({ prKey, workspaceId, prNumber, entry, running, error, earlier, onOpenInDiff }: PrGuideProps) {
  const write = useSetAtom(writePrGuideAtom);
  const cancel = useSetAtom(cancelPrGuideAtom);
  const select = useSetAtom(selectGuideChunkAtom);
  const toggle = useSetAtom(toggleGuideChunkAtom);
  const setSettingsOpen = useSetAtom(settingsOpenAtom);
  const requestSettingsSection = useSetAtom(settingsSectionRequestAtom);

  // Stable callbacks keep a keypress from rendering every chunk of the page again.
  const openRef = useRef(onOpenInDiff);
  openRef.current = onOpenInDiff;
  const onOpen = useCallback((chunk: number) => openRef.current(chunk), []);
  const onSelect = useCallback((chunk: number) => select({ key: prKey, chunk }), [select, prKey]);
  const onToggle = useCallback((chunk: number) => toggle({ key: prKey, chunk }), [toggle, prKey]);

  const errorWords = error && (ERROR_WORDS[error.code] ?? (error.message?.slice(0, 200) || "The guide could not be written."));

  const notices = (
    <>
      {running && (
        <div className="flex flex-wrap items-center justify-center gap-2">
          <span role="status" className="flex items-center gap-1.5 text-muted-foreground">
            <PulseDots />
            Writing the guide…
          </span>
          <button key="cancel" type="button" onClick={() => cancel(prKey)} className={BUTTON}>
            Cancel
          </button>
        </div>
      )}
      {errorWords && (
        <div className="flex flex-wrap items-center justify-center gap-2 rounded border border-destructive/30 bg-destructive/10 px-2 py-1 text-foreground">
          <span role="alert" className="[overflow-wrap:anywhere]">{errorWords}</span>
          {error && SETTINGS_CODES.has(error.code) && (
            <button
              type="button"
              onClick={() => {
                requestSettingsSection("ai-model");
                setSettingsOpen(true);
              }}
              className={BUTTON}
            >
              Open Settings
            </button>
          )}
        </div>
      )}
    </>
  );

  if (!entry) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 px-4 text-center text-[11px]">
        {notices}
        {!running && (
          <>
            <button key="write" type="button" onClick={() => void write({ workspaceId, prNumber })} className={BUTTON}>
              Write guide
            </button>
            <span className="text-muted-foreground">
              Sends the title, description and diff of this pull request to your AI summaries model.
            </span>
          </>
        )}
      </div>
    );
  }

  const { guide, active } = entry;
  const openSection = sectionIndexOf(guide, active);

  return (
    <div className="text-[11px]">
      <div className="flex flex-col items-start gap-1.5 border-b border-border/50 px-3 py-2">
        {earlier && (
          <div className="flex flex-wrap items-center gap-2 rounded border border-yellow-500/30 bg-yellow-500/10 px-2 py-1 text-foreground">
            <span>This guide is for an earlier version.</span>
            {!running && (
              <button key="update" type="button" onClick={() => void write({ workspaceId, prNumber })} className={BUTTON}>
                Update guide
              </button>
            )}
          </div>
        )}
        {notices}
        <span className="text-muted-foreground">Written by AI from this pull request. Check the code.</span>
        <span className="text-muted-foreground">
          The model read {readInFull(guide)} of {guide.order.length} chunks in full.
        </span>
        {guide.descriptionCut && (
          <span className="text-muted-foreground">The description was too long: the model read only its start.</span>
        )}
      </div>
      {guide.sections.map((section, i) => (
        <GuideSectionView
          key={i}
          guide={guide}
          section={section}
          active={i === openSection ? active : null}
          collapsed={entry.collapsed}
          onSelect={onSelect}
          onToggle={onToggle}
          onOpen={onOpen}
        />
      ))}
    </div>
  );
}

const Explanation = memo(function Explanation({ text }: { text: string }) {
  return <MarkdownView content={text} gateRemoteImages />;
});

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
}

function GuideSectionView({ guide, section, active, collapsed, ...actions }: GuideSectionViewProps) {
  const open = active !== null;
  const page = open ? pageOf(section, active) : null;
  const atStart = page ? startsCollapsed(guide, page.chunks) : null;
  const total = section.chunks.length;

  return (
    <div role="region" aria-label={section.title} className="border-b border-border/50">
      <div className="px-3 pt-2">
        {total === 0 ? (
          <span className="text-[12px] font-medium text-foreground/90 [overflow-wrap:anywhere]">{section.title}</span>
        ) : (
          <button
            type="button"
            aria-expanded={open}
            onClick={() => actions.onSelect(section.chunks[0])}
            className="flex w-full items-center gap-1 rounded text-left text-[12px] font-medium text-foreground/90 hover:bg-secondary/50"
          >
            <ChevronRight size={10} className={`shrink-0 transition-transform ${open ? "rotate-90" : ""}`} />
            <span className="[overflow-wrap:anywhere]">{section.title}</span>
          </button>
        )}
      </div>
      {section.explanation && <Explanation text={section.explanation} />}
      <div className="flex flex-wrap items-center gap-x-2 px-3 pb-2 pt-1 font-mono text-[10px]">
        {section.files.map((file) => (
          <span key={file} className="text-muted-foreground [overflow-wrap:anywhere]">{file}</span>
        ))}
        <span className="text-green-400">+{section.adds}</span>
        <span className="text-red-400">-{section.removes}</span>
      </div>
      {page && total > GUIDE_PAGE_SIZE && (
        <div className="flex flex-wrap items-center gap-2 px-3 pb-2">
          <span className="text-muted-foreground">
            Chunks {page.start + 1} to {page.start + page.chunks.length} of {total}
          </span>
          {page.start > 0 && (
            <button type="button" onClick={() => actions.onSelect(section.chunks[page.start - GUIDE_PAGE_SIZE])} className={BUTTON}>
              Previous chunks
            </button>
          )}
          {page.start + GUIDE_PAGE_SIZE < total && (
            <button type="button" onClick={() => actions.onSelect(section.chunks[page.start + GUIDE_PAGE_SIZE])} className={BUTTON}>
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
  hunk: Hunk;
  showFile: boolean;
  active: boolean;
  collapsed: boolean;
  mark: string | null;
}

const GuideChunk = memo(function GuideChunk({
  number,
  hunk,
  showFile,
  active,
  collapsed,
  mark,
  onSelect,
  onToggle,
  onOpen,
}: GuideChunkProps) {
  const headerRef = useRef<HTMLDivElement>(null);
  const clickedRef = useRef(false);
  useEffect(() => {
    // Centering a clicked chunk would move it away from the pointer.
    if (active) headerRef.current?.scrollIntoView({ behavior: "smooth", block: clickedRef.current ? "nearest" : "center" });
    clickedRef.current = false;
  }, [active]);
  const lineCount = hunk.body.length;

  return (
    <>
      {showFile && (
        <div className="border-t border-border/30 px-3 py-1 font-mono text-[11px] text-foreground/85 [overflow-wrap:anywhere]">
          {hunk.ownFile}
        </div>
      )}
      <div role="group" aria-label={`Chunk ${number}`} aria-current={active ? "true" : undefined}>
        <div
          ref={headerRef}
          onClick={() => {
            clickedRef.current = !active;
            onSelect(number);
          }}
          style={{ scrollMarginTop: "8px" }}
          className={`flex cursor-pointer items-center gap-1 border-t px-2 py-0.5 font-mono transition-colors ${
            active
              ? "border-t-blue-500/40 border-l-2 border-l-blue-500 bg-blue-500/15"
              : "border-t-border/30 bg-secondary/30 hover:bg-secondary/50"
          }`}
        >
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  aria-label={collapsed ? "Expand chunk" : "Collapse chunk"}
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggle(number);
                    e.currentTarget.blur();
                  }}
                  className="flex size-4 shrink-0 items-center justify-center rounded text-muted-foreground/70 hover:bg-secondary"
                />
              }
            >
              <ChevronRight size={10} className={`transition-transform ${collapsed ? "" : "rotate-90"}`} />
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">{collapsed ? "Expand (Space)" : "Collapse (Space)"}</TooltipContent>
          </Tooltip>
          <span className={`truncate text-[10px] ${active ? "text-blue-400" : "text-muted-foreground"}`}>
            {hunk.heading}
          </span>
          {collapsed && (
            <span className="shrink-0 text-[10px] text-muted-foreground/50">
              {lineCount} {lineCount === 1 ? "line" : "lines"}
            </span>
          )}
          {mark && <span className="shrink-0 rounded bg-yellow-500/20 px-1 font-sans text-[10px] text-foreground">{mark}</span>}
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpen(number);
                  }}
                  className="ml-auto shrink-0 rounded px-1 font-sans text-[10px] text-muted-foreground hover:bg-secondary hover:text-foreground"
                />
              }
            >
              Open in Diff
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">Open this chunk in the Diff view{active && " (G)"}</TooltipContent>
          </Tooltip>
        </div>
        {!collapsed && (
          <div className="overflow-x-auto font-mono text-[11px] leading-[18px]" style={{ tabSize: 4 }}>
            <div className="w-max min-w-full">
              {hunk.body.map((line, i) => <DiffRow key={i} chunk={hunk} row={{ kind: "line", line }} />)}
            </div>
          </div>
        )}
      </div>
    </>
  );
});
