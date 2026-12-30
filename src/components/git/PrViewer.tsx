import { useState, useEffect, useLayoutEffect, useCallback, useMemo, useRef } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { invoke } from "@/lib/tauri";
import { useStaleGuard } from "@/hooks/useStaleGuard";
import { withBoundedEntry } from "@/lib/boundedRecord";
import { open as openShell } from "@tauri-apps/plugin-shell";
import {
  prAnnotationsMapAtom,
  prAnnotationsKey,
  transitionAfterCleanupAction,
  cleanupMergedSession,
  gitChipModeAtom,
  prFilesCacheAtom,
  selectedPrFileAtom,
  prDiffCacheMapAtom,
  prsCacheMapAtom,
  PR_DIFF_CACHE_MAX,
  PR_DIFF_TTL_MS,
  prDraftMapAtom,
  prOpenBusyMapAtom,
  refreshGitInfoAtom,
  type PrAnnotation,
  type PrChecks,
  type PrDraft,
} from "@/stores/git";
import {
  activeSessionIdAtom,
  workspacesAtom,
} from "@/stores/workspace";
import { gitInfoMapAtom, refreshPrInfoAction } from "@/stores/git";
import type { Tab } from "@/stores/rightPanel";
import { toastsAtom } from "@/stores/toast";
import { selectedConflictFileMapAtom, conflictsZenOpenAtom } from "@/stores/conflict";
import { zenModeAtom, zenActiveZoneAtom, prZenAtom } from "@/stores/zenMode";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import {
  ChevronUp,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  GitMerge,
  MessageSquare,
  Sparkles,
  Trash2,
  X,
  AlertTriangle,
  Check,
  Circle,
  FolderOpen,
  GitBranch,
} from "lucide-react";
import { Kbd } from "@/components/ui/kbd";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import { owningSession, usePrBranchOpen } from "@/components/git/prBranchSession";
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { isButtonByKeyboard } from "@/lib/keyboardFocus";
import { mergeAfterConfirm, prViewerKeyAction } from "@/lib/prViewerKeys";
import { withHiddenMarks } from "@/components/diff/HiddenChars";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { focusZoneAtom } from "@/stores/shortcuts";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { PulseDots } from "@/components/ui/PulseDots";
import { ShortcutKbd } from "@/components/ui/ShortcutKbd";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { diffFiles, fileLineCounts } from "@/lib/prDiff";
import { ownsCopyKeys, useCopyDiff } from "@/hooks/useCopyDiff";
import { buildDiffModel, chunkPatch, mapChunks, type DiffChunk, type DiffModel, type ModelSection } from "@/lib/diffModel";
import { keepUnchanged } from "@/lib/diffReuse";
import { DiffRows, type DiffNote, type DiffRowsHandle } from "@/components/diff/DiffRows";
import { CopyDiffButton, DiffPath, DiffStat, ViewedButton, ViewedMarkIcon } from "@/components/diff/DiffHeader";
import {
  listState,
  markOf,
  prDiffState,
  refreshViewedPrAtom,
  toggleViewedPrAtom,
  viewedPrFilesMapAtom,
  type PrFileText,
} from "@/stores/viewedFiles";
import { PrDraftNote, PrSavedNote } from "@/components/git/PrNotes";
import { fetchPrDiff } from "@/lib/prDiffFetch";
import {
  buildAllChanges,
  entryAt,
  isEarlierGuide,
  locateChunk,
  sectionIndexOf,
  sectionStops,
  translatablePieces,
} from "@/lib/prGuide";
import { TranslateButton, TranslationNotice } from "@/components/plan/TranslationControls";
import { useTranslation } from "@/hooks/useTranslation";
import { PrGuide } from "@/components/git/PrGuide";
import {
  prChangesPlaceMapAtom,
  prDescriptionMapAtom,
  prGuideErrorMapAtom,
  prGuideJobMapAtom,
  prGuideMapAtom,
  prViewModeMapAtom,
  readPrDescriptionAtom,
  selectGuideChunkAtom,
  setPrViewModeAtom,
  stepGuideChunkAtom,
  stepGuideSectionAtom,
  switchToGuideAtom,
  writePrGuideAtom,
  toggleGuideChunkAtom,
  toggleGuideReviewedAtom,
  type PrViewMode,
} from "@/stores/prGuide";
import { withHint } from "@/lib/shortcutHint";

interface PrTabData {
  workspaceId: string;
  prNumber: number;
  title: string;
  state: string;
  url: string;
  baseRefName: string;
  headRefName: string;
  updatedAt: string;
}

interface ShownPr {
  prKey: string;
  text: string;
  model: DiffModel;
  active: number;
  collapsed: Set<number>;
}

function nextShown(previous: ShownPr | null, prKey: string, text: string, model: DiffModel): ShownPr {
  if (previous?.prKey !== prKey) return { prKey, text, model, active: 0, collapsed: new Set() };
  // Another read of the same text keeps the model, so the list does not take it for a refresh.
  if (previous.text === text) return previous;
  const kept = keepUnchanged(previous.model, model);
  const mapped = mapChunks(previous.model.chunks, kept.chunks, previous.active, previous.collapsed);
  return { prKey, text, model: kept, ...mapped };
}

const NO_CHUNKS: DiffChunk[] = [];

// One listed file can hold the sections of several files when a name is quoted.
function sectionsOf(chunks: DiffChunk[], sections: ModelSection[]): ModelSection[] {
  const shownFiles = new Set(chunks.map((chunk) => chunk.ownFile));
  return sections.filter((section) => shownFiles.has(section.ownFile));
}
const NOTHING_COLLAPSED: ReadonlySet<number> = new Set();
// At text size 100: the padding of a saved note and one line of its text; the whole draft.
const NOTE_PADDING = 12;
const NOTE_LINE = 18;
const DRAFT_HEIGHT = 110;

interface PrViewerProps {
  data: PrTabData;
  /// Gates the keyboard listener. Pass `false` while the viewer is mounted
  /// but not the focused surface (e.g. parent re-renders behind a modal).
  /// Defaults to `true` since the viewer is typically only mounted when it
  /// is the active surface (chip body or active tab).
  isActive?: boolean;
  /// Set `true` when the viewer is rendered inside Zen's viewer zone. The
  /// listener gate then keys off `zenActiveZoneAtom === "viewer"` instead
  /// of bailing on any open Zen overlay.
  inZen?: boolean;
  /// Open the file picker overlay on first mount. PrsChip flips this on when
  /// the user presses Enter on a PR row so they pick which file to read
  /// instead of being dropped onto the diff's first file.
  defaultPickerOpen?: boolean;
}

export function PrViewer({ data, isActive = true, inZen = false, defaultPickerOpen = false }: PrViewerProps) {
  const { hint, keys: shortcutKeys } = useShortcutHints();
  const pickerKeys = shortcutKeys("toggle-file-picker");
  const { workspaceId, prNumber, title, state, url, baseRefName, headRefName } = data;

  const [shown, setShown] = useState<ShownPr | null>(null);
  const [error, setError] = useState<string | null>(null);
  const prDiffCacheMap = useAtomValue(prDiffCacheMapAtom);
  const setPrDiffCacheMap = useSetAtom(prDiffCacheMapAtom);
  const [checks, setChecks] = useState<PrChecks | null>(null);
  const [merging, setMerging] = useState(false);
  const [applying, setApplying] = useState(false);
  /// Per-PR active file. Lifted to a global atom keyed by PR identity so the
  /// Zen sidebar can show the same file list and stay in sync with the
  /// viewer's selection. PrViewer mirrors the Diff panel's "one file at a
  /// time" pattern; the picker (Ctrl+Shift+K) swaps files.
  const prKey = prAnnotationsKey(workspaceId, prNumber);
  // Guards fetchDiff/fetchChecks results against a stale PR selection — the
  // key matches the diff-cache key (workspaceId:prNumber), not prNumber alone,
  // since two workspaces can show the same PR number.
  const capture = useStaleGuard(prKey);
  const [selectedPrMap, setSelectedPrMap] = useAtom(selectedPrFileAtom);
  const selectedFile = selectedPrMap[prKey] ?? null;
  const setSelectedFile = useCallback(
    (next: string | null) => {
      setSelectedPrMap((prev) => ({ ...prev, [prKey]: next }));
    },
    [setSelectedPrMap, prKey],
  );
  const setPrFilesCache = useSetAtom(prFilesCacheAtom);
  const view = useAtomValue(prViewModeMapAtom)[prKey] ?? "diff";
  const inGuide = view === "guide";
  const setViewMode = useSetAtom(setPrViewModeAtom);
  const guideEntry = useAtomValue(prGuideMapAtom)[prKey];
  const guideRunning = !!useAtomValue(prGuideJobMapAtom)[prKey];
  const guideError = useAtomValue(prGuideErrorMapAtom)[prKey];
  const prList = useAtomValue(prsCacheMapAtom)[workspaceId];
  const listed = prList?.data.find((p) => p.number === prNumber);
  const listedHead = listed?.head_ref_oid;
  const guideEarlier = !!guideEntry && isEarlierGuide(guideEntry.guide, listedHead, prList?.fetchedAt ?? 0);
  const selectGuideChunk = useSetAtom(selectGuideChunkAtom);
  const stepGuideChunk = useSetAtom(stepGuideChunkAtom);
  const stepGuideSection = useSetAtom(stepGuideSectionAtom);
  const toggleGuideChunk = useSetAtom(toggleGuideChunkAtom);
  const toggleGuideReviewed = useSetAtom(toggleGuideReviewedAtom);
  const switchToGuide = useSetAtom(switchToGuideAtom);
  const writeGuide = useSetAtom(writePrGuideAtom);
  const changesPlace = useAtomValue(prChangesPlaceMapAtom)[prKey];
  const description = useAtomValue(prDescriptionMapAtom)[prKey];
  const readDescription = useSetAtom(readPrDescriptionAtom);
  // The full view keeps the row it was opened with, so only the list knows of a later update.
  const updatedAt = listed?.updated_at ?? data.updatedAt;
  const [pickerOpen, setPickerOpen] = useState(defaultPickerOpen && !inGuide);
  const pickerShown = pickerOpen && !inGuide;
  const pressCopyRef = useRef<(whole: boolean) => void>(() => {});
  const lastFocusRef = useRef<HTMLElement | null>(null);
  const shownViewRef = useRef(view);
  const [pickerCursor, setPickerCursor] = useState(0);

  const containerRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<DiffRowsHandle>(null);
  const scrolledSourceRef = useRef<string | null>(null);
  const annotationInputRef = useRef<HTMLTextAreaElement>(null);
  const stateRef = useRef(state);
  const mergingRef = useRef(false);
  const performMergeRef = useRef<() => void>(() => {});
  const prIdentityRef = useRef({ workspaceId, prNumber });
  const applyRef = useRef<() => void>(() => {});
  const applyingRef = useRef(false);
  const mergeConfirmOpenRef = useRef(false);
  const requestMergeRef = useRef<() => Promise<void>>(async () => {});
  const openSessionRef = useRef<() => Promise<void>>(async () => {});

  const annotationsMap = useAtomValue(prAnnotationsMapAtom);
  const setAnnotationsMap = useSetAtom(prAnnotationsMapAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const workspaces = useAtomValue(workspacesAtom);
  const gitInfoMap = useAtomValue(gitInfoMapAtom);
  const draft = useAtomValue(prDraftMapAtom)[prKey];
  const opening = useAtomValue(prOpenBusyMapAtom)[prKey] ?? false;
  const refreshGitInfo = useSetAtom(refreshGitInfoAtom);
  const openSessionOnBranch = usePrBranchOpen();
  const addToast = useSetAtom(toastsAtom);
  const setSelectedConflictMap = useSetAtom(selectedConflictFileMapAtom);
  const setChipModeMap = useSetAtom(gitChipModeAtom);
  const refreshPrInfo = useSetAtom(refreshPrInfoAction);
  const transitionAfterCleanup = useSetAtom(transitionAfterCleanupAction);
  const zenState = useAtomValue(zenModeAtom);
  const conflictsZen = useAtomValue(conflictsZenOpenAtom);
  const prZen = useAtomValue(prZenAtom);
  const zenZone = useAtomValue(zenActiveZoneAtom);
  const anyZenOpen = zenState.open || conflictsZen || prZen !== null;
  const listenerActive = inZen
    ? anyZenOpen && zenZone === "viewer"
    : !anyZenOpen;

  const annotationsKey = useMemo(
    () => prAnnotationsKey(workspaceId, prNumber),
    [workspaceId, prNumber],
  );
  const annotations = useMemo<PrAnnotation[]>(
    () => annotationsMap[annotationsKey] ?? [],
    [annotationsMap, annotationsKey],
  );

  /// Find the session in the workspace whose worktree branch matches the PR's
  /// head ref. Used to gate Apply with Agent (so we don't write a prompt
  /// into a session whose worktree has nothing to do with the PR).
  const owningSessionId = useMemo(
    () => owningSession(workspaces, workspaceId, headRefName, gitInfoMap, activeSessionId),
    [workspaces, workspaceId, headRefName, gitInfoMap, activeSessionId],
  );

  const isOwningSessionActive = owningSessionId !== null && owningSessionId === activeSessionId;

  // A session not opened since the app started has no branch in the map, and it can own this one.
  useEffect(() => {
    const known = appStore.get(gitInfoMapAtom);
    const sessions = appStore.get(workspacesAtom).find((w) => w.id === workspaceId)?.sessions ?? [];
    for (const { id } of sessions) if (!known[id]) void refreshGitInfo(id);
  }, [workspaceId, prNumber, refreshGitInfo]);

  // The cached branch can name a worktree whose folder was deleted since it was read.
  useEffect(() => {
    if (owningSessionId) void refreshGitInfo(owningSessionId);
  }, [owningSessionId, prKey, refreshGitInfo]);

  /// Fetch + parse the PR diff. Cache the raw text by `${workspaceId}:${prNumber}`
  /// so flipping back to a recently-viewed PR is instant. The parsed form is
  /// held only by the viewer, never by the cache.
  const fetchDiff = useCallback(() => {
    setError(null);
    const fresh = capture();
    fetchPrDiff(workspaceId, prNumber)
      .then((text) => {
        const cacheKey = `${workspaceId}:${prNumber}`;
        // Cache write stays unguarded — it's per-PR keyed and safe to apply
        // even if this PR is no longer displayed.
        setPrDiffCacheMap((prev) =>
          withBoundedEntry(prev, cacheKey, { text, fetchedAt: Date.now() }, PR_DIFF_CACHE_MAX),
        );
        if (!fresh()) return;
        const model = buildDiffModel(text);
        setShown((previous) => nextShown(previous, prKey, text, model));
      })
      .catch((err: unknown) => {
        if (fresh()) setError(String(err));
      });
  }, [workspaceId, prNumber, prKey, setPrDiffCacheMap, capture]);

  // The diff of another PR is never shown under this one, not even while it loads.
  const current = shown?.prKey === prKey ? shown : null;
  const hunks = current?.model.chunks ?? NO_CHUNKS;
  const collapsedHunks = current?.collapsed ?? NOTHING_COLLAPSED;

  const prFiles = useMemo(() => diffFiles(hunks), [hunks]);

  const model = current?.model;
  const changes = useMemo(
    () => (inGuide && !guideEntry && model ? buildAllChanges(model) : null),
    [inGuide, guideEntry, model],
  );
  const changesEntry = useMemo(() => changes && entryAt(changes, changesPlace), [changes, changesPlace]);
  const guideShown = guideEntry ?? changesEntry;
  const guideTarget = { key: prKey, changes };
  const openSection = guideEntry ? sectionIndexOf(guideEntry.guide, guideEntry.active) : -1;
  const canMarkReviewed = inGuide && openSection >= 0;

  useEffect(() => {
    if (inGuide) void readDescription({ workspaceId, prNumber, updatedAt });
  }, [inGuide, workspaceId, prNumber, updatedAt, readDescription]);

  const translationPieces = useMemo(
    () => translatablePieces(guideEntry?.guide, description?.shown ?? null),
    [guideEntry?.guide, description?.shown],
  );
  const translationText = useMemo(() => translationPieces.map((p) => p.text).join("\n\n"), [translationPieces]);
  // A first read that is still out would change the document right after a press.
  const descriptionSettled = !!description && (description.shown !== null || description.failedFor !== null);
  const translationId = `pr-guide:${prKey}`;
  const translationSession = workspaces
    .find((w) => w.id === workspaceId)
    ?.sessions.some((s) => s.id === activeSessionId)
    ? activeSessionId
    : null;
  const translationView = useTranslation({
    docId: translationId,
    loaded:
      inGuide && descriptionSettled && translationText ? { docId: translationId, text: translationText } : null,
    pieces: translationPieces,
    sessionId: translationSession,
    listens: inZen || prZen === null,
    fallbackRef: scrollRef,
  });

  /// +/- counts per file, derived once from the parsed lines so the picker
  /// can show "M src/foo.ts +12 -3" badges without re-walking on every key.
  const fileStats = useMemo(() => fileLineCounts(hunks.flatMap((h) => h.body)), [hunks]);

  const sections = current?.model.sections;
  const fileTexts = useMemo<PrFileText[]>(() => {
    const byFile = new Map<string, DiffChunk[]>();
    for (const hunk of hunks) {
      const own = byFile.get(hunk.filePath);
      if (own) own.push(hunk);
      else byFile.set(hunk.filePath, [hunk]);
    }
    return prFiles.map((path) => ({
      path,
      diff_text: sectionsOf(byFile.get(path) ?? [], sections ?? []).map((s) => s.text).join(""),
    }));
  }, [prFiles, hunks, sections]);
  const fileTextsRef = useRef(fileTexts);
  fileTextsRef.current = fileTexts;
  const refreshViewed = useSetAtom(refreshViewedPrAtom);
  const toggleViewed = useSetAtom(toggleViewedPrAtom);
  const viewedMarks = useAtomValue(viewedPrFilesMapAtom)[prKey];

  useEffect(() => {
    void refreshViewed({ workspaceId, prNumber, files: fileTexts });
  }, [refreshViewed, workspaceId, prNumber, fileTexts]);

  const viewedText = inGuide ? undefined : fileTexts.find((file) => file.path === selectedFile)?.diff_text;
  const canMarkViewed = !error && !!viewedText;

  async function pressViewed() {
    if (!canMarkViewed || !selectedFile || !viewedText) return;
    const asked = prIdentityRef.current;
    await toggleViewed({ workspaceId, prNumber, path: selectedFile, diffText: viewedText });
    // A diff that arrived during the save had its check ignored, and no timer asks again.
    const now = prIdentityRef.current;
    if (now.workspaceId !== asked.workspaceId || now.prNumber !== asked.prNumber) return;
    const files = fileTextsRef.current;
    if (files.some((file) => file.path === selectedFile && file.diff_text !== viewedText)) {
      await refreshViewed({ workspaceId, prNumber, files });
    }
  }

  const visibleHunks = useMemo<DiffChunk[]>(
    () => (selectedFile ? hunks.filter((h) => h.filePath === selectedFile) : []),
    [hunks, selectedFile],
  );
  // Without a file name, as with a quoted name that comes first, every chunk shows.
  const listChunks = selectedFile ? visibleHunks : hunks;
  const source = JSON.stringify([workspaceId, prNumber, selectedFile]);

  const selectChunk = useCallback((index: number) => {
    setShown((previous) => previous && { ...previous, active: index });
  }, []);

  // Another file starts at its first chunk, unless the active one is already in it.
  const storedActive = current?.active ?? 0;
  const activeHunk = visibleHunks.some((h) => h.index === storedActive)
    ? storedActive
    : (visibleHunks[0]?.index ?? storedActive);

  useEffect(() => {
    if (activeHunk !== storedActive) selectChunk(activeHunk);
  }, [activeHunk, storedActive, selectChunk]);

  // Default-select the first file when the diff loads and nothing is picked.
  // Skipped if the atom already remembers a previous selection — closing and
  // reopening the same PR keeps the user where they were.
  useEffect(() => {
    if (selectedFile) return;
    if (prFiles.length === 0) return;
    setSelectedFile(prFiles[0]);
  }, [selectedFile, prFiles, setSelectedFile]);

  // Publish the parsed file list + per-file +/- counts to the global cache so
  // the Zen sidebar (a separate component tree) can render the same list
  // without re-fetching the diff.
  useEffect(() => {
    if (prFiles.length === 0) return;
    const entries = prFiles.map((p) => ({
      path: p,
      adds: fileStats[p]?.adds ?? 0,
      removes: fileStats[p]?.removes ?? 0,
    }));
    setPrFilesCache((prev) => ({ ...prev, [prKey]: entries }));
  }, [prFiles, fileStats, prKey, setPrFilesCache]);

  const fetchChecks = useCallback(() => {
    const fresh = capture();
    invoke<PrChecks | null>("get_pr_checks", { workspaceId, prNumber })
      .then((res) => {
        if (fresh()) setChecks(res);
      })
      .catch(() => {
        if (fresh()) setChecks(null);
      });
  }, [workspaceId, prNumber, capture]);

  /// Hydrate from the diff cache on mount: re-opening the same PR within
  /// PR_DIFF_TTL_MS skips the network round-trip and the spinner. A stale
  /// cache still seeds the parsed view immediately while a background
  /// refresh fetches the latest diff in place.
  useEffect(() => {
    const cacheKey = `${workspaceId}:${prNumber}`;
    const cached = prDiffCacheMap[cacheKey];
    setError(null);
    if (cached) {
      const model = buildDiffModel(cached.text);
      setShown((previous) => nextShown(previous, prKey, cached.text, model));
      const fresh = Date.now() - cached.fetchedAt < PR_DIFF_TTL_MS;
      if (!fresh) fetchDiff();
    } else {
      fetchDiff();
    }
    fetchChecks();
    // prDiffCacheMap intentionally omitted: read for the staleness gate,
    // must not retrigger on cache mutation (would cause refetch loop).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspaceId, prNumber, fetchDiff, fetchChecks]);

  // The full view and the prefetch also write the cache. A viewer that kept its older text
  // would write a viewed mark over it. Below the full view it waits: nothing can act on it there.
  const cachedText = prDiffCacheMap[prKey]?.text;
  const covered = !inZen && anyZenOpen;
  const shownText = current?.text;
  useEffect(() => {
    if (cachedText === undefined || covered || cachedText === shownText) return;
    setError(null);
    setShown((previous) =>
      previous?.prKey === prKey && previous.text === cachedText
        ? previous
        : nextShown(previous, prKey, cachedText, buildDiffModel(cachedText)),
    );
  }, [cachedText, covered, shownText, prKey]);

  const navigateHunk = useCallback((direction: -1 | 1) => {
    const idx = visibleHunks.findIndex((h) => h.index === activeHunk);
    const next = visibleHunks[Math.max(0, Math.min(visibleHunks.length - 1, idx + direction))];
    if (!next || next.index === activeHunk) return;
    selectChunk(next.index);
    listRef.current?.scrollToChunk(next.index, "center");
  }, [visibleHunks, activeHunk, selectChunk]);

  const toggleCollapse = useCallback((index: number) => {
    setShown((previous) => {
      if (!previous) return previous;
      const collapsed = new Set(previous.collapsed);
      if (!collapsed.delete(index)) collapsed.add(index);
      return { ...previous, collapsed };
    });
  }, []);

  const setDraft = useCallback((next: PrDraft | undefined) => {
    appStore.set(prDraftMapAtom, (prev) => ({ ...prev, [prKey]: next }));
  }, [prKey]);

  function focusDraft() {
    requestAnimationFrame(() => {
      listRef.current?.revealNote(activeHunk);
      annotationInputRef.current?.focus();
    });
  }

  function startAnnotating() {
    const open = appStore.get(prDraftMapAtom)[prKey];
    if (open?.hunkIndex !== activeHunk) {
      if (open?.text.trim()) storeAnnotation(open);
      const existing = appStore
        .get(prAnnotationsMapAtom)[annotationsKey]
        ?.find((a) => a.hunkIndex === activeHunk);
      setDraft({ hunkIndex: activeHunk, text: existing?.text ?? "" });
    }
    focusDraft();
  }

  const cancelAnnotating = useCallback(() => {
    setDraft(undefined);
    requestAnimationFrame(() => scrollRef.current?.focus());
  }, [setDraft]);

  const storeAnnotation = useCallback(({ hunkIndex, text }: PrDraft) => {
    const trimmed = text.trim();
    setAnnotationsMap((prev) => {
      const list = prev[annotationsKey] ?? [];
      const filtered = list.filter((a) => a.hunkIndex !== hunkIndex);
      if (trimmed.length === 0) {
        return { ...prev, [annotationsKey]: filtered };
      }
      const newAnn: PrAnnotation = {
        id: `${hunkIndex}-${Date.now()}`,
        hunkIndex,
        text: trimmed,
      };
      return { ...prev, [annotationsKey]: [...filtered, newAnn] };
    });
  }, [annotationsKey, setAnnotationsMap]);

  const saveAnnotation = useCallback(() => {
    const open = appStore.get(prDraftMapAtom)[prKey];
    if (!open) return;
    storeAnnotation(open);
    cancelAnnotating();
  }, [prKey, storeAnnotation, cancelAnnotating]);

  const deleteAnnotation = useCallback((id: string) => {
    setAnnotationsMap((prev) => {
      const list = prev[annotationsKey] ?? [];
      return { ...prev, [annotationsKey]: list.filter((a) => a.id !== id) };
    });
  }, [annotationsKey, setAnnotationsMap]);

  const draftHunk = draft?.hunkIndex;
  const noteFor = useCallback((chunk: DiffChunk): DiffNote | null => {
    const hunkIndex = chunk.index;
    if (draftHunk === hunkIndex) {
      return {
        height: DRAFT_HEIGHT,
        pinned: true,
        node: (
          <PrDraftNote
            prKey={prKey}
            inputRef={annotationInputRef}
            onChange={(text) => setDraft({ hunkIndex, text })}
            onSave={saveAnnotation}
            onCancel={cancelAnnotating}
          />
        ),
      };
    }
    const annotation = annotations.find((a) => a.hunkIndex === hunkIndex);
    if (!annotation) return null;
    return {
      height: NOTE_PADDING + NOTE_LINE * annotation.text.split("\n").length,
      node: <PrSavedNote annotation={annotation} onDelete={deleteAnnotation} />,
    };
  }, [draftHunk, annotations, prKey, setDraft, saveAnnotation, cancelAnnotating, deleteAnnotation]);

  const noteMark = useCallback(
    (chunk: DiffChunk) =>
      annotations.some((a) => a.hunkIndex === chunk.index) ? (
        <MessageSquare size={10} className="ml-auto shrink-0 text-amber-400" />
      ) : null,
    [annotations],
  );

  function clearAllAnnotations() {
    setAnnotationsMap((prev) => {
      const copy = { ...prev };
      delete copy[annotationsKey];
      return copy;
    });
  }

  function applyWithAgent() {
    if (!isOwningSessionActive || annotations.length === 0) return;
    const sid = owningSessionId;
    if (!sid) return;
    if (applyingRef.current) return;
    applyingRef.current = true;
    setApplying(true);

    const sorted = [...annotations].sort((a, b) => a.hunkIndex - b.hunkIndex);
    const blocks = sorted.map((a) => {
      const hunk = hunks.find((h) => h.index === a.hunkIndex);
      const anchor = hunk
        ? `${hunk.filePath} @@ ${hunk.label || `hunk ${hunk.index + 1}`}`
        : `hunk ${a.hunkIndex + 1}`;
      return `### ${anchor}\n${a.text}`;
    });

    const prompt = [
      `Apply the following review feedback to PR #${prNumber} (${title}).`,
      `Each block names the file + chunk anchor, then the requested change.`,
      `Edit the worktree, run any local checks, then commit and push when done.`,
      ``,
      ...blocks,
      ``,
      `Once you've pushed, I'll refresh the PR Viewer and resolve the annotations.`,
    ].join("\n");

    invoke("deliver_prompt_to_session", { sessionId: sid, text: prompt })
      .then(() => {
        addToast({
          message: "Apply with Agent",
          description: `Sent ${annotations.length} annotation${annotations.length === 1 ? "" : "s"} to the session terminal.`,
          type: "success",
        });
      })
      .catch((err: unknown) => {
        addToast({
          message: "Apply failed",
          description: String(err),
          type: "error",
        });
      })
      .finally(() => {
        applyingRef.current = false;
        setApplying(false);
      });
  }

  const performMerge = useCallback(() => {
    setMerging(true);
    invoke<void>("gh_pr_merge", { workspaceId, prNumber })
      .then(() => {
        addToast({
          message: "PR merged",
          description: `PR #${prNumber} merged into ${baseRefName}.`,
          type: "success",
        });
        if (owningSessionId) {
          cleanupMergedSession(owningSessionId)
            .then((res) => transitionAfterCleanup({
              deletedSessionId: owningSessionId,
              workspaceId,
              warnings: res.warnings,
              archivedPlansPath: res.archived_plans_path,
            }))
            .catch((err: unknown) => {
              void refreshPrInfo({ sessionId: owningSessionId, force: true });
              addToast({
                message: "Cleanup failed",
                description: String(err),
                type: "error",
              });
            });
        } else {
          addToast({
            message: "Cleanup skipped",
            description: "No local session matched this PR's branch — nothing to delete.",
            type: "info",
          });
        }
      })
      .catch((err: unknown) => {
        const msg = String(err);
        if (msg.includes("mergeable=false")) {
          addToast({
            message: "Merge blocked",
            description: "PR has conflicts. Opening the conflicts tab.",
            type: "info",
          });
          if (owningSessionId) {
            setChipModeMap((prev) => ({ ...prev, [owningSessionId]: "conflicts" }));
            // Clear pre-selection so ConflictsPanel falls back to the first
            // conflicted file from the new state.
            setSelectedConflictMap((prev) => {
              const copy = { ...prev };
              delete copy[owningSessionId];
              return copy;
            });
          }
        } else {
          addToast({
            message: "Merge failed",
            description: msg,
            type: "error",
          });
        }
      })
      .finally(() => setMerging(false));
  }, [workspaceId, prNumber, baseRefName, owningSessionId, addToast, setChipModeMap, setSelectedConflictMap, transitionAfterCleanup, refreshPrInfo]);

  /// Only for a gesture of the user: the switch to the guide can start a run.
  function showView(next: PrViewMode) {
    if (next === "guide") switchToGuide({ workspaceId, prNumber });
    else setViewMode({ key: prKey, view: next });
  }

  /// A key that was pressed on another part of the panel is no consent to send code to a model.
  function isOwnKey(target: Node | null): boolean {
    const own = containerRef.current;
    if (!own || !target) return false;
    // Without a focused element, or with the panel itself focused, the zone tells whose key it is.
    return own.contains(target)
      || (target.contains(own) && (inZen || appStore.get(focusZoneAtom) === "panel"));
  }

  function openInDiff(chunk: number | undefined) {
    showView("diff");
    if (!guideShown || chunk === undefined) return;
    selectGuideChunk({ ...guideTarget, chunk });
    const target = locateChunk(guideShown.guide.hunks, chunk, hunks);
    if (!target) return;
    setSelectedFile(target.filePath);
    selectChunk(target.index);
  }

  useEffect(() => {
    if (shownViewRef.current === view) return;
    shownViewRef.current = view;
    if (view === "guide") setPickerOpen(false);
  }, [view]);

  // The list starts at the top when it mounts and for another file, wherever the active chunk is.
  useLayoutEffect(() => {
    const list = listRef.current;
    if (!list) {
      scrolledSourceRef.current = null;
      return;
    }
    if (scrolledSourceRef.current === source) return;
    scrolledSourceRef.current = source;
    list.scrollToChunk(activeHunk, "center");
  });

  // A removed control leaves the focus on the body, where the panel's keys no longer reach.
  useLayoutEffect(() => {
    const last = lastFocusRef.current;
    if (!last || last.isConnected || document.activeElement !== document.body) return;
    lastFocusRef.current = null;
    scrollRef.current?.focus();
  });

  const canUpdateGuide = inGuide && guideEarlier && !guideRunning;
  const copied = sectionsOf(listChunks, sections ?? []);
  const shownSection = guideShown?.guide.sections[sectionIndexOf(guideShown.guide, guideShown.active)];
  const { copyChunk, copySections } = useCopyDiff();
  const pressCopy = (whole: boolean) => {
    if (inGuide) {
      if (!guideShown) return;
      const { hunks: guideHunks, parts } = guideShown.guide;
      const hunk = guideHunks[guideShown.active - 1];
      if (whole) copySections(parts.filter((part) => shownSection?.files.includes(part.ownFile)));
      else if (hunk) copyChunk(chunkPatch(hunk, guideHunks, parts));
      return;
    }
    const hunk = visibleHunks.find((h) => h.index === activeHunk);
    if (whole) copySections(copied);
    else if (hunk) copyChunk(chunkPatch(hunk, hunks, sections ?? []));
  };
  pressCopyRef.current = pressCopy;

  stateRef.current = state;
  mergingRef.current = merging;
  performMergeRef.current = performMerge;
  prIdentityRef.current = { workspaceId, prNumber };
  applyRef.current = applyWithAgent;

  async function requestMergeConfirm() {
    if (mergeConfirmOpenRef.current) return;
    if (stateRef.current !== "OPEN" || mergingRef.current) return;
    mergeConfirmOpenRef.current = true;
    const requested = prIdentityRef.current;
    let confirmed = false;
    try {
      confirmed = await confirm({
        title: `Merge PR #${prNumber}?`,
        body: `Merge into <b>${escapeHtml(baseRefName)}</b>.` +
          (annotations.length > 0 ? ` ${annotations.length} annotation${annotations.length === 1 ? "" : "s"} unresolved.` : ""),
        confirmLabel: "Merge",
        destructive: true,
      });
    } finally {
      mergeConfirmOpenRef.current = false;
    }
    const now = prIdentityRef.current;
    if (!mergeAfterConfirm({
      confirmed,
      captured: requested,
      current: { ...now, state: stateRef.current, merging: mergingRef.current },
    })) return;
    performMergeRef.current();
  }
  requestMergeRef.current = requestMergeConfirm;
  openSessionRef.current = () => openSessionOnBranch(workspaceId, prNumber);

  // Keyboard handling at window level, gated by `isActive` and Zen state, so
  // exactly one PrViewer listener is live at any moment. Outside the full view
  // it also needs the panel: a key meant for the sidebar must not act on the
  // pull request, and G can start a paid model run.
  useEffect(() => {
    if (!isActive) return;
    if (!listenerActive) return;
    function handleKeyDown(e: KeyboardEvent) {
      if (document.querySelector('[data-slot="dialog-content"]')) return;
      const target = e.target as HTMLElement | null;
      const panel = inZen ? null : containerRef.current?.closest("[data-focus-zone='panel']");
      if (panel && !panel.contains(target) && appStore.get(focusZoneAtom) !== "panel") return;
      const inField = target?.tagName === "INPUT"
        || target?.tagName === "TEXTAREA"
        || !!target?.closest?.("[data-pr-draft]")
        || !!target?.closest(".cm-editor")
        || target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      // A button that the mouse left focused must not take Space away from the chunk.
      if (e.code === "Space" && isButtonByKeyboard(target)) return;
      if (e.defaultPrevented || appStore.get(leaderPendingAtom)) return;

      const guide = guideShown?.guide;
      const action = prViewerKeyAction(e, {
        view,
        pickerOpen: pickerShown,
        hunkCount: inGuide ? guide?.order.length ?? 0 : visibleHunks.length,
        fileCount: inGuide ? (guide ? sectionStops(guide).length : 0) : prFiles.length,
        canMerge: stateRef.current === "OPEN"
          && !mergingRef.current
          && !appStore.get(prDraftMapAtom)[prKey],
        canOpenSession: !owningSessionId && !appStore.get(prOpenBusyMapAtom)[prKey],
        canMarkViewed: canMarkViewed && !target?.closest?.("[data-focus-zone='linear']"),
        canMarkReviewed: canMarkReviewed && !target?.closest?.("[data-focus-zone='linear']"),
        canCopy: (inGuide || !error) && ownsCopyKeys(target),
        canUpdateGuide: canUpdateGuide && isOwnKey(target),
      });
      if (!action) return;
      e.preventDefault();
      e.stopPropagation();
      switch (action) {
        case "picker-close":
          setPickerOpen(false);
          return;
        case "picker-next":
          setPickerCursor((i) => (i + 1) % prFiles.length);
          return;
        case "picker-prev":
          setPickerCursor((i) => (i - 1 + prFiles.length) % prFiles.length);
          return;
        case "picker-pick": {
          const pick = prFiles[pickerCursor];
          if (pick) {
            setSelectedFile(pick);
            setPickerOpen(false);
          }
          return;
        }
        case "toggle-view":
          if (inGuide) openInDiff(guideShown?.active);
          else if (isOwnKey(target)) showView("guide");
          else setViewMode({ key: prKey, view: "guide" });
          return;
        case "hunk-next":
          if (inGuide) stepGuideChunk({ ...guideTarget, step: 1 });
          else navigateHunk(1);
          return;
        case "hunk-prev":
          if (inGuide) stepGuideChunk({ ...guideTarget, step: -1 });
          else navigateHunk(-1);
          return;
        case "toggle-collapse":
          if (!inGuide) toggleCollapse(activeHunk);
          else if (guideShown) toggleGuideChunk({ ...guideTarget, chunk: guideShown.active });
          return;
        case "annotate":
          startAnnotating();
          return;
        case "toggle-viewed":
          void pressViewed();
          return;
        case "toggle-reviewed":
          toggleGuideReviewed({ key: prKey, section: openSection });
          return;
        case "copy-chunk":
          pressCopyRef.current(false);
          return;
        case "copy-diff":
          pressCopyRef.current(true);
          return;
        case "update-guide":
          void writeGuide({ workspaceId, prNumber });
          return;
        case "merge":
          void requestMergeRef.current();
          return;
        case "open-session":
          void openSessionRef.current();
          return;
        case "file-prev":
        case "file-next": {
          if (inGuide) {
            stepGuideSection({ ...guideTarget, step: action === "file-next" ? 1 : -1 });
            return;
          }
          if (!selectedFile) return;
          const idx = prFiles.indexOf(selectedFile);
          if (idx === -1) return;
          const nextIdx = action === "file-next"
            ? (idx + 1) % prFiles.length
            : (idx - 1 + prFiles.length) % prFiles.length;
          const next = prFiles[nextIdx];
          if (next) setSelectedFile(next);
          return;
        }
      }
    }
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visibleHunks, prKey, isActive, activeHunk, annotations.length, owningSessionId, toggleCollapse, listenerActive, inZen, pickerShown, prFiles, pickerCursor, selectedFile, setSelectedFile, view, guideShown, changes, openSection, hunks, canMarkViewed, viewedText, canUpdateGuide, error]);

  // External Ctrl+Shift+K → toggle the picker. When opened, snap the picker
  // cursor to the currently-selected file so j/k starts from a useful spot.
  useEffect(() => {
    if (!isActive || !listenerActive) return;
    function onToggle() {
      if (view === "guide") setViewMode({ key: prKey, view: "diff" });
      // The shortcut works from every zone, and the picker is driven by keys that need the panel.
      if (!inZen && !pickerShown && appStore.get(focusZoneAtom) !== "panel") {
        appStore.set(focusZoneAtom, "panel");
        containerRef.current?.focus();
      }
      setPickerOpen((open) => {
        if (!open) {
          const idx = selectedFile ? prFiles.indexOf(selectedFile) : -1;
          setPickerCursor(idx >= 0 ? idx : 0);
        }
        return !open;
      });
    }
    document.addEventListener("nergal:toggle-file-picker", onToggle);
    return () => document.removeEventListener("nergal:toggle-file-picker", onToggle);
  }, [isActive, listenerActive, selectedFile, prFiles, view, prKey, setViewMode, inZen, pickerShown]);

  // Ctrl+Shift+R routes here when the user is on the PRs chip (see the
  // revise-or-resolve handler in shortcuts.ts). applyWithAgent is the same
  // path the footer button uses; it no-ops when there are no annotations or
  // the owning session isn't active, so the shortcut is safe to fire blind.
  useEffect(() => {
    if (!isActive || !listenerActive || inGuide) return;
    function onApply() { applyRef.current(); }
    document.addEventListener("nergal:apply-pr-annotations", onApply);
    return () => document.removeEventListener("nergal:apply-pr-annotations", onApply);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isActive, listenerActive, inGuide, annotations.length, owningSessionId, isOwningSessionActive]);

  // Steal focus when the panel zone wrapper gets focused (Alt+Left/Right).
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const panel = el.closest("[data-focus-zone='panel']") as HTMLElement | null;
    if (!panel) return;
    function handleFocus(e: FocusEvent) {
      if (e.target === panel) scrollRef.current?.focus();
    }
    panel.addEventListener("focus", handleFocus, true);
    return () => panel.removeEventListener("focus", handleFocus, true);
  }, []);

  useEffect(() => {
    if (isActive) {
      // Focus the container so the keyboard listener's containment check
      // passes immediately on mount; the scroll body still owns wheel/scroll
      // events because focus inside the container is enough.
      containerRef.current?.focus();
    }
  }, [isActive, prNumber]);

  const listShown = !inGuide && !error && hunks.length > 0;

  return (
    <div
      ref={containerRef}
      tabIndex={-1}
      onFocus={(e) => { lastFocusRef.current = e.target; }}
      className="flex h-full flex-col outline-none"
    >
      {/* Header */}
      <div className="flex shrink-0 flex-col gap-1 border-b border-border/50 px-3 py-2">
        <div className="flex items-center gap-2 min-w-0">
          <span className={`shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium ${
            state === "OPEN"
              ? "bg-green-500/15 text-green-400"
              : state === "MERGED"
                ? "bg-purple-500/15 text-purple-400"
                : "bg-muted text-muted-foreground"
          }`}>
            PR #{prNumber}
          </span>
          {title && (
            <Tooltip>
              <TooltipTrigger render={<span className="truncate text-[11px] font-medium text-foreground/90" />}>
                {withHiddenMarks(title)}
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{withHiddenMarks(title)}</TooltipContent>
            </Tooltip>
          )}
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    openShell(url).catch((err) => console.error("[pr] open github failed:", err));
                  }}
                  className="ml-auto flex shrink-0 items-center text-muted-foreground hover:text-foreground"
                />
              }
            >
              <ExternalLink size={11} />
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">Open on GitHub</TooltipContent>
          </Tooltip>
        </div>
        <div className="flex items-center gap-2 text-[10px] text-muted-foreground font-mono">
          <span className="truncate">{withHiddenMarks(headRefName)}</span>
          <ChevronRight size={10} className="shrink-0" />
          <span className="truncate">{withHiddenMarks(baseRefName)}</span>
          {checks && checks.total > 0 && (
            <CiPill checks={checks} />
          )}
          <span className="ml-auto flex shrink-0 items-center gap-1">
            <TranslateButton view={translationView} />
            <ViewStrip active={view} onSelect={showView} />
          </span>
        </div>
        {/* File-picker bar — mirrors the Diff panel: one file at a time, swap
            via Ctrl+Shift+K. Without this, multi-file PRs stack `diff --git`
            sticky headers on collapse and the user can't tell which chunk
            belongs to which file. */}
        {!inGuide && selectedFile && (
          <div className="flex flex-wrap items-center gap-1.5 text-[10px]">
            {prFiles.length > 1 && (
              <>
                <Tooltip>
                  <TooltipTrigger
                    render={
                      <button
                        type="button"
                        onClick={() => {
                          const idx = prFiles.indexOf(selectedFile);
                          if (idx === -1) return;
                          const prev = prFiles[(idx - 1 + prFiles.length) % prFiles.length];
                          if (prev) setSelectedFile(prev);
                        }}
                        className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                        aria-label="Previous file"
                      />
                    }
                  >
                    <ChevronLeft size={12} />
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="text-[10px]">Previous file (Ctrl+←)</TooltipContent>
                </Tooltip>
                <Tooltip>
                  <TooltipTrigger
                    render={
                      <button
                        type="button"
                        onClick={() => {
                          const idx = prFiles.indexOf(selectedFile);
                          if (idx === -1) return;
                          const next = prFiles[(idx + 1) % prFiles.length];
                          if (next) setSelectedFile(next);
                        }}
                        className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                        aria-label="Next file"
                      />
                    }
                  >
                    <ChevronRight size={12} />
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="text-[10px]">Next file (Ctrl+→)</TooltipContent>
                </Tooltip>
              </>
            )}
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    type="button"
                    onClick={() => {
                      const idx = selectedFile ? prFiles.indexOf(selectedFile) : -1;
                      setPickerCursor(idx >= 0 ? idx : 0);
                      setPickerOpen((v) => !v);
                    }}
                    className="flex min-w-0 flex-auto items-center gap-1 rounded text-left text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors px-1 py-0.5"
                  />
                }
              >
                <FolderOpen size={11} className="shrink-0" />
                <span className="min-w-0 flex-1 font-mono text-foreground/85">
                  <DiffPath path={selectedFile} />
                </span>
                <span className="shrink-0 text-muted-foreground/60 tabular-nums">
                  {prFiles.length > 0 && `· ${prFiles.indexOf(selectedFile) + 1}/${prFiles.length}`}
                </span>
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{withHint("Pick file", hint("toggle-file-picker"))}</TooltipContent>
            </Tooltip>
            <span className="text-muted-foreground/40">·</span>
            <span className="font-mono">
              <DiffStat adds={fileStats[selectedFile]?.adds ?? 0} removes={fileStats[selectedFile]?.removes ?? 0} />
            </span>
            {visibleHunks.length > 0 && (
              <span className="ml-auto shrink-0 flex items-center gap-1">
                <span>{(visibleHunks.findIndex((h) => h.index === activeHunk) + 1) || 1}/{visibleHunks.length}</span>
                <button
                  onClick={() => navigateHunk(-1)}
                  className="flex size-4 items-center justify-center rounded text-muted-foreground hover:bg-secondary"
                  aria-label="Previous chunk (K)"
                >
                  <ChevronUp size={10} />
                </button>
                <button
                  onClick={() => navigateHunk(1)}
                  className="flex size-4 items-center justify-center rounded text-muted-foreground hover:bg-secondary"
                  aria-label="Next chunk (J)"
                >
                  <ChevronDown size={10} />
                </button>
              </span>
            )}
            {canMarkViewed && (
              <ViewedButton
                state={prDiffState(markOf(viewedMarks, selectedFile), viewedText ?? "")}
                onToggle={() => void pressViewed()}
              />
            )}
            {copied.length > 0 && (
              <span className={`flex shrink-0 ${visibleHunks.length > 0 ? "" : "ml-auto"}`}>
                <CopyDiffButton sections={copied} keys={visibleHunks.length > 0 ? "Shift+C, or C for the active chunk" : "Shift+C"} />
              </span>
            )}
          </div>
        )}
      </div>

      {/* Body */}
      <div className="relative flex min-h-0 flex-1 flex-col">
        {inGuide && <TranslationNotice view={translationView} />}
        {listShown ? (
          <DiffRows
            ref={listRef}
            scrollRef={scrollRef}
            label={`PR #${prNumber} diff for ${selectedFile ?? ""}`}
            source={source}
            chunks={listChunks}
            split={false}
            activeChunk={activeHunk}
            collapsed={collapsedHunks}
            activeView={isActive && listenerActive}
            onSelectChunk={selectChunk}
            onToggleCollapse={toggleCollapse}
            separatorSlot={noteMark}
            note={noteFor}
          />
        ) : (
          <div
            ref={scrollRef}
            className="min-h-0 flex-1 overflow-y-auto outline-none"
            tabIndex={-1}
            data-scrollable
          >
            {inGuide ? (
              <PrGuide
                prKey={prKey}
                workspaceId={workspaceId}
                prNumber={prNumber}
                shown={guideShown}
                changes={changes}
                running={guideRunning}
                error={guideError}
                earlier={guideEarlier}
                diffError={error}
                onRetryDiff={fetchDiff}
                description={description}
                onRetryDescription={() => void readDescription({ workspaceId, prNumber, updatedAt, retry: true })}
                translation={translationView.translation}
                onOpenInDiff={openInDiff}
              />
            ) : error ? (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-4">
                <AlertTriangle size={20} className="text-red-400" />
                <span className="text-[11px] text-red-400 text-center">{error}</span>
                <button
                  onClick={() => fetchDiff()}
                  className="mt-2 rounded bg-secondary px-3 py-1 text-[10px] text-foreground hover:bg-secondary/70"
                >
                  Retry
                </button>
              </div>
            ) : !current ? (
              <div className="flex h-full flex-col items-center justify-center gap-2 px-6">
                <ProgressBar className="max-w-32" />
                <span className="text-[11px] text-muted-foreground">Loading PR #{prNumber}…</span>
              </div>
            ) : (
              <div className="flex h-full items-center justify-center">
                <span className="text-[11px] text-muted-foreground">No text changes</span>
              </div>
            )}
          </div>
        )}

        {/* File picker overlay — backdrop dims the diff, picker floats over
            it with j/k+Enter nav. Mirrors the Diff panel's FilePickerOverlay
            shape so muscle memory carries over from one panel to the other. */}
        {pickerShown && prFiles.length > 0 && (
          <>
            <div
              className="absolute inset-0 z-30 bg-scrim nergal-blur-sm"
              onClick={() => setPickerOpen(false)}
            />
            <div className="absolute inset-0 z-40 flex items-start justify-center px-6 pt-12 pointer-events-none">
              <div className="pointer-events-auto w-full max-w-md max-h-[60vh] overflow-y-auto rounded border border-border bg-card shadow-lg">
                <div className="sticky top-0 flex items-center justify-between border-b border-border/50 bg-card px-3 py-1.5">
                  <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
                    PR files ({prFiles.length})
                  </span>
                </div>
                {prFiles.map((fp, i) => {
                  const isCursor = pickerCursor === i;
                  const isSelected = selectedFile === fp;
                  const stats = fileStats[fp];
                  const viewed = listState(markOf(viewedMarks, fp));
                  return (
                    <button
                      key={fp}
                      type="button"
                      onMouseEnter={() => setPickerCursor(i)}
                      onClick={() => { setSelectedFile(fp); setPickerOpen(false); }}
                      ref={(el) => { if (el && isCursor) el.scrollIntoView({ block: "nearest" }); }}
                      className={`flex w-full items-center gap-2 px-3 py-1.5 text-left transition-colors border-l-2 ${
                        isCursor
                          ? "border-l-orange-500 bg-orange-500/10"
                          : "border-l-transparent hover:bg-secondary/30"
                      }`}
                    >
                      <span className={`flex-1 truncate font-mono text-[11px] ${
                        isSelected
                          ? "text-foreground"
                          : viewed === "viewed"
                            ? "text-muted-foreground"
                            : "text-foreground/80"
                      }`}>
                        {withHiddenMarks(fp)}
                      </span>
                      <ViewedMarkIcon state={viewed} />
                      {stats && (
                        <span className="shrink-0 font-mono text-[10px]">
                          <span className="text-green-400">+{stats.adds}</span>
                          <span className="text-muted-foreground/40 px-0.5">/</span>
                          <span className="text-red-400">-{stats.removes}</span>
                        </span>
                      )}
                    </button>
                  );
                })}
                <HintBar className="sticky bottom-0">
                  <Hint keys={["j", "k"]}>move</Hint>
                  <Hint keys="enter">pick</Hint>
                  <Hint keys="g">guide</Hint>
                  <Hint keys="esc">close</Hint>
                </HintBar>
              </div>
            </div>
          </>
        )}
      </div>

      <HintBar>
        {(inGuide ? !!guideShown?.guide.order.length : visibleHunks.length > 0) && <Hint keys={["j", "k"]}>hunk</Hint>}
        {!inGuide && visibleHunks.length > 0 && <Hint keys="a">annotate</Hint>}
        {canMarkViewed && <Hint keys="v">viewed</Hint>}
        {canMarkReviewed && <Hint keys="v">reviewed</Hint>}
        {(inGuide ? !!guideShown?.guide.order.length : visibleHunks.length > 0) && <Hint keys="c">copy chunk</Hint>}
        {(inGuide ? !!shownSection : copied.length > 0) && <Hint keys="shift+c">{inGuide ? "copy section" : "copy file"}</Hint>}
        {canUpdateGuide && <Hint keys="u">update guide</Hint>}
        <Hint keys="g">{inGuide ? "diff" : "guide"}</Hint>
        <Hint keys={["ctrl+arrowleft", "ctrl+arrowright"]}>{inGuide ? "section" : "file"}</Hint>
        {prFiles.length > 0 && pickerKeys && <Hint keys={pickerKeys}>picker</Hint>}
        {!owningSessionId && <Hint keys="o">open session</Hint>}
        {state === "OPEN" && !draft && <Hint keys="m">merge</Hint>}
      </HintBar>

      {/* Footer */}
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-t border-border/50 px-3 py-1.5">
        {!inGuide && annotations.length > 0 && (
          <span className="flex items-center gap-1 text-[10px] text-amber-400">
            <MessageSquare size={10} />
            {annotations.length} annotation{annotations.length === 1 ? "" : "s"}
          </span>
        )}
        {!inGuide && annotations.length > 0 && (
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  onClick={clearAllAnnotations}
                  className="flex h-6 items-center gap-1 rounded text-[10px] text-muted-foreground hover:bg-secondary hover:text-foreground"
                />
              }
            >
              <Trash2 size={10} /> Clear
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">Remove all annotations</TooltipContent>
          </Tooltip>
        )}

        {!inGuide && annotations.length > 0 && (
          <Tooltip>
            <TooltipTrigger>
              <span className={!isOwningSessionActive ? "inline-block" : "inline-block"}>
                <button
                  onClick={applyWithAgent}
                  disabled={!isOwningSessionActive || applying}
                  className="flex h-6 items-center gap-1.5 rounded bg-amber-500/15 px-2 text-[10px] font-medium text-amber-300 hover:bg-amber-500/25 disabled:cursor-not-allowed disabled:opacity-50"
                >
                  <Sparkles size={10} /> {applying ? "Sending…" : `Apply with Agent (${annotations.length})`}
                  <ShortcutKbd action="revise-or-resolve" />
                </button>
              </span>
            </TooltipTrigger>
            <TooltipContent side="top" className="max-w-xs text-[10px]">
              {!owningSessionId
                ? `No local session matches this PR's branch (${headRefName}). Open a session whose worktree is on this branch to apply.`
                : !isOwningSessionActive
                  ? `Switch to the session on branch "${headRefName}" — its terminal will receive the prompt.`
                  : `Send ${annotations.length} annotation${annotations.length === 1 ? "" : "s"} as a structured prompt to the session terminal.`}
            </TooltipContent>
          </Tooltip>
        )}

        {(!owningSessionId || opening) && (
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  onClick={() => void openSessionOnBranch(workspaceId, prNumber)}
                  disabled={opening}
                  className="flex h-6 items-center gap-1.5 rounded bg-secondary px-2 text-[10px] font-medium text-foreground/90 hover:bg-secondary/70 disabled:cursor-not-allowed disabled:opacity-50"
                />
              }
            >
              <GitBranch size={10} /> {opening ? "Opening…" : "Open session on branch"}
              <Kbd keys="o" />
            </TooltipTrigger>
            <TooltipContent side="top" className="max-w-xs text-[10px]">
              Open a session on {headRefName}, in a new worktree if none has it
            </TooltipContent>
          </Tooltip>
        )}

        <div className="ml-auto flex items-center gap-2">
          {state !== "OPEN" && (
            <span className="text-[10px] text-muted-foreground">
              PR is {state.toLowerCase()}
            </span>
          )}
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  onClick={() => void requestMergeConfirm()}
                  disabled={merging || state !== "OPEN"}
                  className="flex h-6 items-center gap-1.5 rounded bg-green-500/20 px-2 text-[10px] font-medium text-green-300 hover:bg-green-500/30 disabled:cursor-not-allowed disabled:opacity-50"
                />
              }
            >
              {merging ? <PulseDots count={1} dotClassName="size-1" /> : <GitMerge size={10} />}
              Merge into {baseRefName}
              <Kbd keys="m" />
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">{state === "OPEN" ? `Merge PR #${prNumber} into ${baseRefName}` : "PR is not open"}</TooltipContent>
          </Tooltip>
        </div>
      </div>
    </div>
  );
}

const VIEWS: { view: PrViewMode; label: string }[] = [
  { view: "diff", label: "Diff" },
  { view: "guide", label: "Guide" },
];

function ViewStrip({ active, onSelect }: { active: PrViewMode; onSelect: (view: PrViewMode) => void }) {
  return (
    <span className="flex shrink-0 items-center gap-1 font-sans">
      {VIEWS.map(({ view, label }) => (
        <Tooltip key={view}>
          <TooltipTrigger
            render={
              <button
                type="button"
                onClick={() => onSelect(view)}
                className={`flex shrink-0 items-center rounded-full px-2.5 py-0.5 text-[11px] whitespace-nowrap transition-colors ${
                  active === view
                    ? "bg-secondary text-foreground"
                    : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground/80"
                }`}
                aria-pressed={active === view}
              />
            }
          >
            {label}
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">{`${label} (G)`}</TooltipContent>
        </Tooltip>
      ))}
    </span>
  );
}

function CiPill({ checks }: { checks: PrChecks }) {
  if (checks.failing > 0) {
    return (
      <span className="flex shrink-0 items-center gap-0.5 rounded bg-red-500/15 px-1 text-[10px] text-red-400">
        <X size={9} /> {checks.failing}/{checks.total}
      </span>
    );
  }
  if (checks.pending > 0) {
    return (
      <span className="flex shrink-0 items-center gap-0.5 rounded bg-yellow-500/15 px-1 text-[10px] text-yellow-400">
        <Circle size={9} className="animate-pulse" /> {checks.pending}/{checks.total}
      </span>
    );
  }
  return (
    <span className="flex shrink-0 items-center gap-0.5 rounded bg-green-500/15 px-1 text-[10px] text-green-400">
      <Check size={9} /> {checks.passing}/{checks.total}
    </span>
  );
}

export type { PrTabData };
export type { Tab };
