import { Fragment, useCallback, useEffect, useRef, type ReactNode } from "react";
import { useSetAtom } from "jotai";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { PrGuideDescription } from "@/components/git/PrGuideDescription";
import { GUIDE_BAR_HEIGHT, GUIDE_BUTTON, GuideSectionView } from "@/components/git/PrGuideSection";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { PulseDots } from "@/components/ui/PulseDots";
import { Kbd } from "@/components/ui/kbd";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { readInFull, sectionIndexOf, sectionStops, type Guide, type PrGuideEntry } from "@/lib/prGuide";
import {
  cancelPrGuideAtom,
  selectGuideChunkAtom,
  stepGuideSectionAtom,
  toggleGuideChunkAtom,
  toggleGuideReviewedAtom,
  writePrGuideAtom,
  type PrDescriptionState,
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

interface PrGuideProps {
  prKey: string;
  workspaceId: string;
  prNumber: number;
  /// The written guide, else the changes of the Diff view; null while there is neither.
  shown: PrGuideEntry | null;
  /// The changes of the Diff view while no guide is written.
  changes: Guide | null;
  running: boolean;
  error: PrGuideError | undefined;
  earlier: boolean;
  diffError: string | null;
  onRetryDiff: () => void;
  description: PrDescriptionState | undefined;
  onRetryDescription: () => void;
  translation: ReadonlyMap<string, string> | undefined;
  onOpenInDiff: (chunk: number) => void;
}

export function PrGuide({
  prKey,
  workspaceId,
  prNumber,
  shown,
  changes,
  running,
  error,
  earlier,
  diffError,
  onRetryDiff,
  description,
  onRetryDescription,
  translation,
  onOpenInDiff,
}: PrGuideProps) {
  const write = useSetAtom(writePrGuideAtom);
  const cancel = useSetAtom(cancelPrGuideAtom);
  const select = useSetAtom(selectGuideChunkAtom);
  const toggle = useSetAtom(toggleGuideChunkAtom);
  const toggleReviewed = useSetAtom(toggleGuideReviewedAtom);
  const setSettingsOpen = useSetAtom(settingsOpenAtom);
  const requestSettingsSection = useSetAtom(settingsSectionRequestAtom);
  const written = shown && !changes ? shown.guide : null;

  // Stable callbacks keep a keypress from rendering every chunk of the page again.
  const openRef = useRef(onOpenInDiff);
  openRef.current = onOpenInDiff;
  const onOpen = useCallback((chunk: number) => openRef.current(chunk), []);
  const onSelect = useCallback((chunk: number) => select({ key: prKey, changes, chunk }), [select, prKey, changes]);
  const onToggle = useCallback((chunk: number) => toggle({ key: prKey, changes, chunk }), [toggle, prKey, changes]);

  const descriptionRef = useRef<HTMLDivElement>(null);
  const placedRef = useRef<{ arrivedAt: number; moved: boolean } | null>(null);
  const arrivedAt = shown?.guide.arrivedAt ?? null;
  const moved = !!shown && shown.active !== shown.guide.order[0];
  // Runs after the effects of the chunks, which still have to see the guide before this one.
  useEffect(() => {
    if (arrivedAt !== null) placedRef.current = { arrivedAt, moved };
  }, [arrivedAt, moved]);
  /// The view opens at its top, and a guide that arrives leaves a reader of the description there.
  const staysInPlace = useCallback((arriving: number) => {
    const placed = placedRef.current;
    if (!placed) return true;
    if (placed.arrivedAt === arriving || placed.moved) return false;
    const description = descriptionRef.current;
    const scroller = description?.closest("[data-scrollable]");
    return (
      !!scroller && description!.getBoundingClientRect().bottom > scroller.getBoundingClientRect().top
    );
  }, []);

  const errorWords =
    error &&
    error.code !== "cancelled" &&
    (ERROR_WORDS[error.code] ?? (error.message?.slice(0, 200) || "The guide could not be written."));
  const openSection = shown ? sectionIndexOf(shown.guide, shown.active) : -1;

  return (
    <div className="text-[11px]">
      <div ref={descriptionRef} className="flow-root">
        <PrGuideDescription
          key={prKey}
          prKey={prKey}
          state={description}
          translation={translation}
          onRetry={onRetryDescription}
        />
      </div>
      {earlier && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-y border-yellow-500/30 bg-yellow-500/10 px-3 py-1.5 text-foreground">
          <span>This guide is for an earlier version.</span>
          {!running && (
            <button
              key="update"
              type="button"
              aria-keyshortcuts="U"
              onClick={() => void write({ workspaceId, prNumber })}
              className={GUIDE_BUTTON}
            >
              Update guide
              <span aria-hidden="true" className="inline-flex">
                <Kbd keys="u" />
              </span>
            </button>
          )}
        </div>
      )}
      <div className="flex flex-col items-start gap-1.5 border-b border-border/50 px-3 py-2">
        {running && (
          <div className="flex flex-wrap items-center gap-2">
            <span role="status" className="flex items-center gap-1.5 text-muted-foreground">
              <PulseDots />
              Writing the guide…
            </span>
            <button key="cancel" type="button" onClick={() => cancel(prKey)} className={GUIDE_BUTTON}>
              Cancel
            </button>
          </div>
        )}
        {error && errorWords && (
          <div className="flex w-full flex-wrap items-center gap-2 rounded border border-destructive/30 bg-destructive/10 px-2 py-1 text-foreground">
            <span role="alert" className="[overflow-wrap:anywhere]">{errorWords}</span>
            {SETTINGS_CODES.has(error.code) && (
              <button
                type="button"
                onClick={() => {
                  requestSettingsSection("ai-model");
                  setSettingsOpen(true);
                }}
                className={GUIDE_BUTTON}
              >
                Open Settings
              </button>
            )}
          </div>
        )}
        {written ? (
          <>
            <span className="text-muted-foreground">Written by AI from this pull request. Check the code.</span>
            <span className="text-muted-foreground">
              The model read {readInFull(written)} of {written.order.length} chunks in full.
            </span>
            {written.descriptionCut && (
              <span className="text-muted-foreground">The description was too long: the model read only its start.</span>
            )}
          </>
        ) : (
          !running && (
            <div className="flex flex-wrap items-center gap-2">
              <button key="write" type="button" onClick={() => void write({ workspaceId, prNumber })} className={GUIDE_BUTTON}>
                Write guide
              </button>
              <span className="text-muted-foreground">
                Sends the title, description and diff of this pull request to your AI summaries model.
              </span>
            </div>
          )
        )}
      </div>
      {!written && diffError && (
        <div className="flex flex-wrap items-center gap-2 border-b border-border/50 px-3 py-2 text-foreground">
          <span role="alert" className="[overflow-wrap:anywhere]">{diffError}</span>
          <button type="button" onClick={onRetryDiff} className={GUIDE_BUTTON}>
            Retry
          </button>
        </div>
      )}
      {!shown && !diffError && (
        <div className="flex flex-col items-center gap-2 px-6 py-6">
          <ProgressBar className="max-w-32" />
          <span className="text-muted-foreground">Loading PR #{prNumber}…</span>
        </div>
      )}
      {shown && (
        <GuideBar prKey={prKey} shown={shown} changes={changes} openSection={openSection} />
      )}
      {shown?.guide.sections.length === 0 && (
        <span className="block px-3 py-6 text-center text-muted-foreground">No text changes</span>
      )}
      <Fragment key={arrivedAt}>
        {shown?.guide.sections.map((section, i) => (
          <GuideSectionView
            key={i}
            guide={shown.guide}
            section={section}
            active={i === openSection ? shown.active : null}
            collapsed={shown.collapsed}
            reviewed={written && section.chunks.length > 0 ? shown.reviewed.has(i) : null}
            onToggleReviewed={() => toggleReviewed({ key: prKey, section: i })}
            translation={translation}
            staysInPlace={staysInPlace}
            onSelect={onSelect}
            onToggle={onToggle}
            onOpen={onOpen}
          />
        ))}
      </Fragment>
    </div>
  );
}

interface GuideBarProps {
  prKey: string;
  shown: PrGuideEntry;
  changes: Guide | null;
  openSection: number;
}

function GuideBar({ prKey, shown, changes, openSection }: GuideBarProps) {
  const stepSection = useSetAtom(stepGuideSectionAtom);
  const stops = sectionStops(shown.guide);
  if (stops.length < (changes ? 2 : 1)) return null;
  const at = stops.indexOf(openSection);
  const step = (by: -1 | 1) => stepSection({ key: prKey, changes, step: by });
  return (
    <div
      style={{ height: GUIDE_BAR_HEIGHT }}
      className="sticky top-0 z-10 flex items-center gap-1 overflow-hidden whitespace-nowrap border-b border-border/50 bg-card px-3 text-[10px] text-muted-foreground"
    >
      <StepButton label="Previous section" keys="Ctrl+←" off={at <= 0} onStep={() => step(-1)}>
        <ChevronLeft size={12} />
      </StepButton>
      <span className="tabular-nums text-foreground/85">
        Section {at + 1} of {stops.length}
      </span>
      <StepButton label="Next section" keys="Ctrl+→" off={at === stops.length - 1} onStep={() => step(1)}>
        <ChevronRight size={12} />
      </StepButton>
      {!changes && (
        <span className="ml-auto truncate tabular-nums">
          {shown.reviewed.size} of {stops.length} reviewed
        </span>
      )}
    </div>
  );
}

interface StepButtonProps {
  label: string;
  keys: string;
  off: boolean;
  onStep: () => void;
  children: ReactNode;
}

function StepButton({ label, keys, off, onStep, children }: StepButtonProps) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            aria-label={label}
            // Not `disabled`: that would drop the focus of the reader who just reached the end.
            aria-disabled={off}
            onClick={off ? undefined : onStep}
            className="flex size-5 shrink-0 items-center justify-center rounded transition-colors hover:bg-secondary hover:text-foreground aria-disabled:cursor-not-allowed aria-disabled:opacity-50 aria-disabled:hover:bg-transparent"
          />
        }
      >
        {children}
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">{`${label} (${keys})`}</TooltipContent>
    </Tooltip>
  );
}
