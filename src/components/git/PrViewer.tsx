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
  activePrInChipMapAtom,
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
  type Session,
} from "@/stores/workspace";
import { gitInfoMapAtom, refreshPrInfoAction } from "@/stores/git";
import { addAndActivateSessionAtom } from "@/stores/sessionActivation";
import { rightPanelCollapsedMapAtom } from "@/stores/panelCollapse";
import { openPanel } from "@/stores/shortcuts";
import { useOpenSession } from "@/components/layout/useSidebarController";
import { isZenCovering } from "@/lib/zenCover";
import type { Tab } from "@/stores/rightPanel";
import { toastsAtom } from "@/stores/toast";
import { selectedConflictFileMapAtom, conflictsZenOpenAtom } from "@/stores/conflict";
import { zenModeAtom, zenActiveZoneAtom, prZenAtom, closeZenModeAtom } from "@/stores/zenMode";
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
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { mergeAfterConfirm, prViewerKeyAction } from "@/lib/prViewerKeys";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { PulseDots } from "@/components/ui/PulseDots";
import { ShortcutKbd } from "@/components/ui/ShortcutKbd";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { diffFiles, fileLineCounts, parsePrDiff, type DiffLine, type Hunk } from "@/lib/prDiff";
import { isEarlierGuide, locateChunk } from "@/lib/prGuide";
import { PrDiffRow } from "@/components/git/PrDiffRow";
import { PrGuide } from "@/components/git/PrGuide";
import {
  prGuideErrorMapAtom,
  prGuideJobMapAtom,
  prGuideMapAtom,
  prViewModeMapAtom,
  selectGuideChunkAtom,
  setPrViewModeAtom,
  stepGuideChunkAtom,
  stepGuideSectionAtom,
  toggleGuideChunkAtom,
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

interface LaunchFiles {
  branch: string;
  commit: string;
  files: string[];
}

type PrBranchOpen = { session: Session; created: boolean } | LaunchFiles;

const LAUNCH_FILES_SHOWN = 8;

function launchFilesBody({ branch, files }: LaunchFiles): string {
  const items = files.slice(0, LAUNCH_FILES_SHOWN).map((file) => `<li>${escapeHtml(file)}</li>`);
  if (files.length > LAUNCH_FILES_SHOWN) items.push(`<li>and ${files.length - LAUNCH_FILES_SHOWN} more</li>`);
  return [
    `<strong>${escapeHtml(branch)}</strong> changes files that can run commands on your computer:`,
    `<ul class="list-disc pl-4 break-all">${items.join("")}</ul>`,
    '<p class="mt-2">Open it only if you trust these changes.</p>',
  ].join("");
}

function confirmLaunchFiles(ask: LaunchFiles): Promise<boolean> {
  return confirm({
    title: "Open a session on this branch?",
    body: launchFilesBody(ask),
    confirmLabel: "Open session",
    kind: "warning",
    enterConfirms: false,
    confirmDelayMs: 700,
  });
}

export function PrViewer({ data, isActive = true, inZen = false, defaultPickerOpen = false }: PrViewerProps) {
  const { hint, keys: shortcutKeys } = useShortcutHints();
  const pickerKeys = shortcutKeys("toggle-file-picker");
  const { workspaceId, prNumber, title, state, url, baseRefName, headRefName } = data;

  const [hunks, setHunks] = useState<Hunk[]>([]);
  const [lines, setLines] = useState<DiffLine[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const prDiffCacheMap = useAtomValue(prDiffCacheMapAtom);
  const setPrDiffCacheMap = useSetAtom(prDiffCacheMapAtom);
  const [activeHunk, setActiveHunk] = useState(0);
  const [collapsedHunks, setCollapsedHunks] = useState<Set<number>>(new Set());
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
  const listedHead = prList?.data.find((p) => p.number === prNumber)?.head_ref_oid;
  const guideEarlier = !!guideEntry && isEarlierGuide(guideEntry.guide, listedHead, prList?.fetchedAt ?? 0);
  const selectGuideChunk = useSetAtom(selectGuideChunkAtom);
  const stepGuideChunk = useSetAtom(stepGuideChunkAtom);
  const stepGuideSection = useSetAtom(stepGuideSectionAtom);
  const toggleGuideChunk = useSetAtom(toggleGuideChunkAtom);
  const [pickerOpen, setPickerOpen] = useState(defaultPickerOpen && !inGuide);
  const pickerShown = pickerOpen && !inGuide;
  const lastFocusRef = useRef<HTMLElement | null>(null);
  const shownViewRef = useRef(view);
  const [pickerCursor, setPickerCursor] = useState(0);

  const containerRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const hunkRefs = useRef<Map<number, HTMLDivElement>>(new Map());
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
  const openExistingSession = useOpenSession();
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
  const owningSessionId = useMemo<string | null>(() => {
    const ws = workspaces.find((w) => w.id === workspaceId);
    if (!ws) return null;
    const owners = ws.sessions.filter((s) => gitInfoMap[s.id]?.branch === headRefName);
    const owner =
      owners.find((s) => s.id === activeSessionId) ??
      [...owners].sort((a, b) => b.updated_at - a.updated_at)[0];
    return owner?.id ?? null;
  }, [workspaces, workspaceId, headRefName, gitInfoMap, activeSessionId]);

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
  /// so flipping back to a recently-viewed PR is instant. The parse step
  /// runs each time (it's local and cheap relative to the network call,
  /// and avoids holding both raw + parsed forms in the cache).
  const fetchDiff = useCallback((opts: { background?: boolean } = {}) => {
    if (!opts.background) setLoading(true);
    setError(null);
    const fresh = capture();
    invoke<string>("get_pr_diff", { workspaceId, prNumber })
      .then((text) => {
        const cacheKey = `${workspaceId}:${prNumber}`;
        // Cache write stays unguarded — it's per-PR keyed and safe to apply
        // even if this PR is no longer displayed.
        setPrDiffCacheMap((prev) =>
          withBoundedEntry(prev, cacheKey, { text, fetchedAt: Date.now() }, PR_DIFF_CACHE_MAX),
        );
        if (!fresh()) return;
        const parsed = parsePrDiff(text);
        setLines(parsed.lines);
        setHunks(parsed.hunks);
      })
      .catch((err: unknown) => {
        if (fresh()) setError(String(err));
      })
      .finally(() => {
        if (fresh()) setLoading(false);
      });
  }, [workspaceId, prNumber, setPrDiffCacheMap, capture]);

  const prFiles = useMemo(() => diffFiles(hunks), [hunks]);

  /// +/- counts per file, derived once from the parsed lines so the picker
  /// can show "M src/foo.ts +12 -3" badges without re-walking on every key.
  const fileStats = useMemo(() => fileLineCounts(lines), [lines]);

  const visibleHunks = useMemo<Hunk[]>(
    () => (selectedFile ? hunks.filter((h) => h.filePath === selectedFile) : []),
    [hunks, selectedFile],
  );

  // Snap activeHunk into visibleHunks whenever the file changes so j/k starts
  // from the top of the new file's diff.
  useEffect(() => {
    if (visibleHunks.length === 0) return;
    if (!visibleHunks.find((h) => h.index === activeHunk)) {
      setActiveHunk(visibleHunks[0].index);
    }
  }, [visibleHunks, activeHunk]);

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
    if (cached) {
      const parsed = parsePrDiff(cached.text);
      setLines(parsed.lines);
      setHunks(parsed.hunks);
      const fresh = Date.now() - cached.fetchedAt < PR_DIFF_TTL_MS;
      if (!fresh) fetchDiff({ background: true });
    } else {
      fetchDiff();
    }
    fetchChecks();
    // prDiffCacheMap intentionally omitted: read for the staleness gate,
    // must not retrigger on cache mutation (would cause refetch loop).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspaceId, prNumber, fetchDiff, fetchChecks]);

  const navigateHunk = useCallback((direction: -1 | 1) => {
    setActiveHunk((prev) => {
      const visible = visibleHunks;
      if (visible.length === 0) return prev;
      const idx = visible.findIndex((h) => h.index === prev);
      const nextIdx = idx === -1
        ? 0
        : Math.max(0, Math.min(visible.length - 1, idx + direction));
      const next = visible[nextIdx]?.index ?? prev;
      if (next === prev) return prev;
      const el = hunkRefs.current.get(next);
      if (el) el.scrollIntoView({ behavior: "smooth", block: "center" });
      return next;
    });
  }, [visibleHunks]);

  const toggleCollapse = useCallback((index: number) => {
    setCollapsedHunks((prev) => {
      const next = new Set(prev);
      if (next.has(index)) next.delete(index);
      else next.add(index);
      return next;
    });
  }, []);

  function setDraft(next: PrDraft | undefined) {
    appStore.set(prDraftMapAtom, (prev) => ({ ...prev, [prKey]: next }));
  }

  function focusDraft() {
    requestAnimationFrame(() => annotationInputRef.current?.focus());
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

  function cancelAnnotating() {
    setDraft(undefined);
    requestAnimationFrame(() => scrollRef.current?.focus());
  }

  function storeAnnotation({ hunkIndex, text }: PrDraft) {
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
  }

  function saveAnnotation() {
    const open = appStore.get(prDraftMapAtom)[prKey];
    if (!open) return;
    storeAnnotation(open);
    cancelAnnotating();
  }

  function setOpening(value: boolean) {
    appStore.set(prOpenBusyMapAtom, (prev) => ({ ...prev, [prKey]: value }));
  }

  function showPullRequestIn(session: Session, created: boolean) {
    // Closed first, so no session is ever switched behind a full view.
    if (isZenCovering(
      appStore.get(zenModeAtom),
      appStore.get(conflictsZenOpenAtom),
      appStore.get(prZenAtom),
    )) {
      appStore.set(conflictsZenOpenAtom, false);
      appStore.set(closeZenModeAtom);
    }
    appStore.set(activePrInChipMapAtom, (prev) => ({ ...prev, [workspaceId]: prNumber }));
    appStore.set(gitChipModeAtom, (prev) => ({ ...prev, [session.id]: "prs" }));
    appStore.set(rightPanelCollapsedMapAtom, (prev) => ({ ...prev, [session.id]: false }));
    if (created) {
      appStore.set(addAndActivateSessionAtom, session);
    } else {
      openExistingSession(session);
    }
    openPanel("git", { focus: false });
    void refreshGitInfo(session.id);
  }

  async function openSessionOnBranch() {
    if (appStore.get(prOpenBusyMapAtom)[prKey]) return;
    setOpening(true);
    try {
      const request = { workspaceId, prNumber, activeSessionId: appStore.get(activeSessionIdAtom) };
      let result = await invoke<PrBranchOpen>("open_pr_branch_session", request);
      // Asked again if the branch moves while the dialog is open.
      while ("files" in result) {
        if (!(await confirmLaunchFiles(result))) return;
        result = await invoke<PrBranchOpen>("open_pr_branch_session", {
          ...request,
          acceptedCommit: result.commit,
        });
      }
      const { session, created } = result;
      const listed = appStore.get(workspacesAtom).some((w) => w.sessions.some((s) => s.id === session.id));
      // The backend keeps the row of a deleted session until its undo window ends.
      if (!created && !listed) {
        throw `Session ${session.name} is on this branch and is being deleted. Try again in a few seconds.`;
      }
      showPullRequestIn(session, created);
    } catch (err) {
      addToast({ message: "Could not open session", description: String(err), type: "error" });
    } finally {
      setOpening(false);
    }
  }

  function deleteAnnotation(id: string) {
    setAnnotationsMap((prev) => {
      const list = prev[annotationsKey] ?? [];
      return { ...prev, [annotationsKey]: list.filter((a) => a.id !== id) };
    });
  }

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

  function showView(next: PrViewMode) {
    setViewMode({ key: prKey, view: next });
  }

  function openInDiff(chunk: number | undefined) {
    showView("diff");
    if (!guideEntry || chunk === undefined) return;
    selectGuideChunk({ key: prKey, chunk });
    const target = locateChunk(guideEntry.guide.hunks, chunk, hunks);
    if (!target) return;
    setSelectedFile(target.filePath);
    setActiveHunk(target.index);
  }

  // The rows of the Diff view are mounted only after the view changes.
  useEffect(() => {
    if (shownViewRef.current === view) return;
    shownViewRef.current = view;
    if (view === "guide") setPickerOpen(false);
    else hunkRefs.current.get(activeHunk)?.scrollIntoView({ block: "center" });
  }, [view, activeHunk]);

  // A removed control leaves the focus on the body, where the panel's keys no longer reach.
  useLayoutEffect(() => {
    const last = lastFocusRef.current;
    if (!last || last.isConnected || document.activeElement !== document.body) return;
    lastFocusRef.current = null;
    scrollRef.current?.focus();
  });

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
  openSessionRef.current = openSessionOnBranch;

  // Keyboard handling at window level, gated by `isActive` and Zen state.
  // State-based gating (no DOM focus dependency): exactly one PrViewer
  // listener is live at any moment, regardless of which element holds focus.
  useEffect(() => {
    if (!isActive) return;
    if (!listenerActive) return;
    function handleKeyDown(e: KeyboardEvent) {
      if (document.querySelector('[data-slot="dialog-content"]')) return;
      const target = e.target as HTMLElement | null;
      const inField = target?.tagName === "INPUT"
        || target?.tagName === "TEXTAREA"
        || !!target?.closest?.("[data-pr-draft]")
        || !!target?.closest(".cm-editor")
        || target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      // A button that the mouse left focused must not take Space away from the chunk.
      if (e.code === "Space" && target?.matches("button:focus-visible")) return;
      if (e.defaultPrevented || appStore.get(leaderPendingAtom)) return;

      const guide = guideEntry?.guide;
      const action = prViewerKeyAction(e, {
        view,
        pickerOpen: pickerShown,
        hunkCount: inGuide ? guide?.order.length ?? 0 : visibleHunks.length,
        fileCount: inGuide ? guide?.sections.filter((s) => s.chunks.length > 0).length ?? 0 : prFiles.length,
        canMerge: stateRef.current === "OPEN"
          && !mergingRef.current
          && !appStore.get(prDraftMapAtom)[prKey],
        canOpenSession: !owningSessionId && !appStore.get(prOpenBusyMapAtom)[prKey],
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
          if (inGuide) openInDiff(guideEntry?.active);
          else showView("guide");
          return;
        case "hunk-next":
          if (inGuide) stepGuideChunk({ key: prKey, step: 1 });
          else navigateHunk(1);
          return;
        case "hunk-prev":
          if (inGuide) stepGuideChunk({ key: prKey, step: -1 });
          else navigateHunk(-1);
          return;
        case "toggle-collapse":
          if (!inGuide) toggleCollapse(activeHunk);
          else if (guideEntry) toggleGuideChunk({ key: prKey, chunk: guideEntry.active });
          return;
        case "annotate":
          startAnnotating();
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
            stepGuideSection({ key: prKey, step: action === "file-next" ? 1 : -1 });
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
  }, [visibleHunks, prKey, isActive, activeHunk, annotations.length, owningSessionId, toggleCollapse, listenerActive, pickerShown, prFiles, pickerCursor, selectedFile, setSelectedFile, view, guideEntry, hunks]);

  // External Ctrl+Shift+K → toggle the picker. When opened, snap the picker
  // cursor to the currently-selected file so j/k starts from a useful spot.
  useEffect(() => {
    if (!isActive || !listenerActive) return;
    function onToggle() {
      if (view === "guide") setViewMode({ key: prKey, view: "diff" });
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
  }, [isActive, listenerActive, selectedFile, prFiles, view, prKey, setViewMode]);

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
    const el = scrollRef.current;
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
                {title}
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{title}</TooltipContent>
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
          <span className="truncate">{headRefName}</span>
          <ChevronRight size={10} className="shrink-0" />
          <span className="truncate">{baseRefName}</span>
          {checks && checks.total > 0 && (
            <CiPill checks={checks} />
          )}
          <ViewStrip active={view} onSelect={showView} />
        </div>
        {/* File-picker bar — mirrors the Diff panel: one file at a time, swap
            via Ctrl+Shift+K. Without this, multi-file PRs stack `diff --git`
            sticky headers on collapse and the user can't tell which chunk
            belongs to which file. */}
        {!inGuide && selectedFile && (
          <div className="flex items-center gap-1.5 text-[10px]">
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
                    className="flex shrink-0 items-center gap-1 rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors px-1 py-0.5"
                  />
                }
              >
                <FolderOpen size={11} />
                <span className="font-mono text-foreground/85 truncate max-w-[18rem]">{selectedFile}</span>
                <span className="text-muted-foreground/60 tabular-nums">
                  {prFiles.length > 0 && `· ${prFiles.indexOf(selectedFile) + 1}/${prFiles.length}`}
                </span>
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{withHint("Pick file", hint("toggle-file-picker"))}</TooltipContent>
            </Tooltip>
            <span className="text-muted-foreground/40">·</span>
            <span className="font-mono">
              <span className="text-green-400">+{fileStats[selectedFile]?.adds ?? 0}</span>
              <span className="text-muted-foreground/40 px-0.5">/</span>
              <span className="text-red-400">-{fileStats[selectedFile]?.removes ?? 0}</span>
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
          </div>
        )}
      </div>

      {/* Body */}
      <div
        ref={scrollRef}
        className="relative flex-1 overflow-y-auto outline-none"
        tabIndex={-1}
        data-scrollable
      >
        {inGuide ? (
          <PrGuide
            prKey={prKey}
            workspaceId={workspaceId}
            prNumber={prNumber}
            entry={guideEntry}
            running={guideRunning}
            error={guideError}
            earlier={guideEarlier}
            onOpenInDiff={openInDiff}
          />
        ) : loading && lines.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 px-6">
            <ProgressBar className="max-w-32" />
            <span className="text-[11px] text-muted-foreground">Loading PR #{prNumber}…</span>
          </div>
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
        ) : lines.length === 0 ? (
          <div className="flex h-full items-center justify-center">
            <span className="text-[11px] text-muted-foreground">No diff content</span>
          </div>
        ) : (
          <div className="font-mono text-[11px] leading-[18px]" role="region" aria-label={`PR #${prNumber} diff for ${selectedFile ?? ""}`}>
            {lines.map((line, i) => {
              // File boundary rows are no longer rendered — the file name is
              // shown in the header bar now. Skip non-selected files entirely
              // so the renderer only walks the active file's lines.
              if (line.type === "file") return null;
              if (selectedFile && line.filePath !== selectedFile) return null;

              if (line.type !== "header" && line.hunkIndex >= 0 && collapsedHunks.has(line.hunkIndex)) {
                return null;
              }

              if (line.type === "header") {
                const isActive = line.hunkIndex === activeHunk;
                const isCollapsed = collapsedHunks.has(line.hunkIndex);
                const annotation = annotations.find((a) => a.hunkIndex === line.hunkIndex);
                return (
                  <div key={i}>
                    <div
                      ref={(el) => { if (el) hunkRefs.current.set(line.hunkIndex, el); }}
                      onClick={() => setActiveHunk(line.hunkIndex)}
                      style={{ scrollMarginTop: "8px" }}
                      className={`flex cursor-pointer items-center gap-1 border-t px-2 py-0.5 transition-colors ${
                        isActive
                          ? "border-t-blue-500/40 border-l-2 border-l-blue-500 bg-blue-500/15"
                          : "border-t-border/30 bg-secondary/30 hover:bg-secondary/50"
                      }`}
                    >
                      <Tooltip>
                        <TooltipTrigger
                          render={
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                toggleCollapse(line.hunkIndex);
                                (e.currentTarget as HTMLElement).blur();
                              }}
                              className="flex size-4 shrink-0 items-center justify-center rounded text-muted-foreground/70 hover:bg-secondary"
                            />
                          }
                        >
                          <ChevronRight size={10} className={`transition-transform ${isCollapsed ? "" : "rotate-90"}`} />
                        </TooltipTrigger>
                        <TooltipContent side="bottom" className="text-[10px]">{isCollapsed ? "Expand (Space)" : "Collapse (Space)"}</TooltipContent>
                      </Tooltip>
                      <span className={`text-[10px] truncate ${isActive ? "text-blue-400" : "text-muted-foreground"}`}>
                        {line.content}
                      </span>
                      {isCollapsed && (
                        <span className="text-[10px] text-muted-foreground/50">
                          collapsed
                        </span>
                      )}
                      {annotation && (
                        <MessageSquare size={10} className="ml-auto shrink-0 text-amber-400" />
                      )}
                    </div>
                    {annotation && draft?.hunkIndex !== line.hunkIndex && (
                      <div className="flex items-start gap-2 border-l-2 border-amber-500/60 bg-amber-500/5 px-3 py-1.5">
                        <MessageSquare size={11} className="mt-0.5 shrink-0 text-amber-400" />
                        <span className="flex-1 whitespace-pre-wrap text-[11px] text-foreground/90 font-sans">
                          {annotation.text}
                        </span>
                        <button
                          onClick={() => deleteAnnotation(annotation.id)}
                          className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-red-400"
                          aria-label="Delete annotation"
                        >
                          <Trash2 size={10} />
                        </button>
                      </div>
                    )}
                    {draft?.hunkIndex === line.hunkIndex && (
                      <div data-pr-draft className="flex flex-col gap-1 border-l-2 border-amber-500/60 bg-amber-500/5 px-3 py-2">
                        <textarea
                          ref={annotationInputRef}
                          value={draft.text}
                          onChange={(e) => setDraft({ hunkIndex: line.hunkIndex, text: e.target.value })}
                          onKeyDown={(e) => {
                            if (e.key === "Escape") {
                              e.preventDefault();
                              cancelAnnotating();
                            } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                              e.preventDefault();
                              saveAnnotation();
                            }
                          }}
                          placeholder="What should change in this chunk? (e.g. use Set instead of Array)"
                          rows={3}
                          className="w-full resize-none rounded bg-card border border-border/50 px-2 py-1 text-[11px] text-foreground/90 outline-none focus:border-amber-500/50 font-sans"
                        />
                        <div className="flex items-center gap-2 text-[10px] text-muted-foreground">
                          <button
                            onClick={saveAnnotation}
                            className="flex h-6 items-center gap-1 rounded bg-amber-500/20 px-2 text-amber-300 hover:bg-amber-500/30"
                          >
                            Save <Kbd keys="ctrl+enter" />
                          </button>
                          <button
                            onClick={cancelAnnotating}
                            className="flex h-6 items-center gap-1 rounded text-muted-foreground hover:bg-secondary"
                          >
                            <X size={10} /> Esc
                          </button>
                          <span className="ml-auto">Empty + save = delete</span>
                        </div>
                      </div>
                    )}
                  </div>
                );
              }

              return <PrDiffRow key={i} line={line} />;
            })}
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
                      <span className={`flex-1 truncate font-mono text-[11px] ${isSelected ? "text-foreground" : "text-foreground/80"}`}>
                        {fp}
                      </span>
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
                  <Hint keys="esc">close</Hint>
                </HintBar>
              </div>
            </div>
          </>
        )}
      </div>

      <HintBar>
        {(inGuide ? !!guideEntry?.guide.order.length : visibleHunks.length > 0) && <Hint keys={["j", "k"]}>hunk</Hint>}
        {!inGuide && visibleHunks.length > 0 && <Hint keys="a">annotate</Hint>}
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
                  onClick={() => void openSessionOnBranch()}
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
    <span className="ml-auto flex shrink-0 items-center gap-1 font-sans">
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
