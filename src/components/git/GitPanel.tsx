import { useEffect, useCallback, useRef, useState } from "react";
import { invoke, subscribe } from "@/lib/tauri";
import { open as openShell } from "@tauri-apps/plugin-shell";
import { onCtlDomainChanged } from "@/lib/ctl/domainSubscribe";
import { focusIfPanelZone } from "@/lib/panelFocus";
import {
  refreshGitInfoAtom,
  refreshConflictedFilesAtom,
  activeConflictedFilesAtom,
  prChecksMapAtom,
  prsCacheMapAtom,
  localBranchesCacheAtom,
  stashCountMapAtom,
  gitHeaderMapAtom,
  prInfoMapAtom,
  prSignalMapAtom,
  refreshPrInfoAction,
  pendingMergeMapAtom,
  PRS_CACHE_TTL_MS,
  STASH_CACHE_TTL_MS,
  SESSION_GIT_TTL_MS,
  transitionAfterCleanupAction,
  gitChipModeAtom,
  type ChipMode,
  type PrChecks,
  type PrSummary,
} from "@/stores/git";
import { shouldRefreshPr } from "@/stores/prSignal";
import { triggerMergeAtom, expandGitZen } from "@/stores/shortcuts";
import { toastsAtom } from "@/stores/toast";
import { selectedConflictFileMapAtom } from "@/stores/conflict";
import { useSetAtom, useAtomValue, useAtom } from "jotai";
import { isSessionClosed } from "@/stores/sessionScope";
import {
  GitBranch,
  ExternalLink,
  AlertTriangle,
  Check,
  CircleDashed,
  Maximize2,
  Pencil,
} from "lucide-react";
import { Kbd } from "@/components/ui/kbd";
import { PulseDots } from "@/components/ui/PulseDots";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import { sessionToWorkspaceMapAtom, workspacesAtom, type Workspace } from "@/stores/workspace";
import { ChipStrip } from "./chips/ChipStrip";
import { FilesChip } from "./chips/FilesChip";
import { HistoryChip } from "./chips/HistoryChip";
import { StashesChip } from "./chips/StashesChip";
import { PrsChip } from "./chips/PrsChip";
import { ConflictsChip } from "./chips/ConflictsChip";
import { BranchesChip } from "./chips/BranchesChip";
import { orphanBranchCount } from "@/lib/localBranches";
import { loadLocalBranches } from "@/stores/localBranchesLoader";

interface PrInfo {
  number: number;
  title: string;
  state: string;
  url: string;
}

interface GitPanelProps {
  sessionId: string;
}

// Outside the component: a read can answer after the panel unmounted and mounted again.
let lastChecksRead = 0;
const answeredChecksRead = new Map<string, number>();

export function GitPanel({ sessionId }: GitPanelProps) {
  const refreshGit = useSetAtom(refreshGitInfoAtom);
  const refreshConflicts = useSetAtom(refreshConflictedFilesAtom);
  const conflictedFiles = useAtomValue(activeConflictedFilesAtom);
  const transitionAfterCleanup = useSetAtom(transitionAfterCleanupAction);
  const [prChecksMap, setPrChecksMap] = useAtom(prChecksMapAtom);
  const triggerMergeSignal = useAtomValue(triggerMergeAtom);
  const addToast = useSetAtom(toastsAtom);
  const setSelectedConflictMap = useSetAtom(selectedConflictFileMapAtom);
  const [completing, setCompleting] = useState(false);
  const sessionToWorkspace = useAtomValue(sessionToWorkspaceMapAtom);
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const chipModeMap = useAtomValue(gitChipModeAtom);
  const setChipModeMap = useSetAtom(gitChipModeAtom);
  const prsCacheMap = useAtomValue(prsCacheMapAtom);
  const setPrsCacheMap = useSetAtom(prsCacheMapAtom);
  const branchesCache = useAtomValue(localBranchesCacheAtom);
  const setBranchesCache = useSetAtom(localBranchesCacheAtom);
  const stashCountMap = useAtomValue(stashCountMapAtom);
  const setStashCountMap = useSetAtom(stashCountMapAtom);
  const gitHeaderMap = useAtomValue(gitHeaderMapAtom);
  const setGitHeaderMap = useSetAtom(gitHeaderMapAtom);
  const prInfoMap = useAtomValue(prInfoMapAtom);
  const prSignalMap = useAtomValue(prSignalMapAtom);
  const refreshPrInfo = useSetAtom(refreshPrInfoAction);
  const prInfoMapRef = useRef(prInfoMap);
  prInfoMapRef.current = prInfoMap;
  const prSignalMapRef = useRef(prSignalMap);
  prSignalMapRef.current = prSignalMap;
  const pendingMergeMap = useAtomValue(pendingMergeMapAtom);
  const setPendingMergeMap = useSetAtom(pendingMergeMapAtom);
  const [renamingBranch, setRenamingBranch] = useState(false);
  const [branchInput, setBranchInput] = useState("");

  // Mount-time focus (canonical right-panel pattern — the sibling ClickUp/
  // Linear/CrossSession panels do the same). focusIfPanelZone only grabs focus
  // when the panel zone is the intended target, so a session-switch restore
  // does not steal the terminal prompt (BUG-09).
  useEffect(() => {
    const timer = setTimeout(() => focusIfPanelZone(rootRef.current), 50);
    return () => clearTimeout(timer);
  }, []);

  const workspaceId: string | null = sessionToWorkspace[sessionId] ?? null;
  const chipMode: ChipMode = chipModeMap[sessionId] ?? "files";
  const workspaces = useAtomValue(workspacesAtom);
  const setWorkspaces = useSetAtom(workspacesAtom);
  const workspaceIsGit = workspaces.find((w) => w.id === workspaceId)?.is_git ?? true;
  const [initializingGit, setInitializingGit] = useState(false);

  /// All header + counts derive from caches: switching to a session that's
  /// been visited paints the panel instantly with the last-known values.
  /// Background fetches refresh in place — no spinner, no flash.
  const headerEntry = gitHeaderMap[sessionId];
  const branch = headerEntry?.branch ?? "";
  const ahead = headerEntry?.ahead ?? 0;
  const prInfo: PrInfo | null = prInfoMap[sessionId]?.data ?? null;
  const prInfoNumber = prInfo?.number;
  const prInfoState = prInfo?.state;
  const ciChecks = prInfo?.state === "OPEN" ? prChecksMap[sessionId]?.[prInfo.number] : undefined;
  const pendingMerge = pendingMergeMap[sessionId]?.pending ?? false;
  const prCount = workspaceId
    ? (prsCacheMap[workspaceId]?.data.filter((p) => p.state === "OPEN").length ?? 0)
    : 0;
  const stashCount = stashCountMap[sessionId]?.count ?? 0;
  const branchCount = orphanBranchCount(workspaceId ? (branchesCache[workspaceId] ?? []) : []);

  const setChipMode = useCallback((mode: ChipMode) => {
    setChipModeMap((prev) => ({ ...prev, [sessionId]: mode }));
  }, [sessionId, setChipModeMap]);

  const refreshHeader = useCallback(() => {
    invoke<{ branch: string; dirty: boolean; ahead: number }>("get_session_git_info", { sessionId })
      .then((info) => {
        setGitHeaderMap((prev) => ({ ...prev, [sessionId]: { branch: info.branch, ahead: info.ahead, fetchedAt: Date.now() } }));
      })
      .catch(() => {});
  }, [sessionId, setGitHeaderMap]);

  const refreshPendingMerge = useCallback(() => {
    invoke<boolean>("has_pending_merge", { sessionId })
      .then((pending) => {
        setPendingMergeMap((prev) => ({ ...prev, [sessionId]: { pending, fetchedAt: Date.now() } }));
      })
      .catch(() => {});
  }, [sessionId, setPendingMergeMap]);

  const refreshStashCount = useCallback(() => {
    invoke<{ index: number }[]>("git_stash_list", { sessionId })
      .then((stashes) => {
        setStashCountMap((prev) => ({ ...prev, [sessionId]: { count: stashes.length, fetchedAt: Date.now() } }));
      })
      .catch(() => {});
  }, [sessionId, setStashCountMap]);

  const refreshPrsList = useCallback((wsId: string) => {
    invoke<PrSummary[]>("list_prs", { workspaceId: wsId })
      .then((rows) => {
        setPrsCacheMap((prev) => ({ ...prev, [wsId]: { data: rows, fetchedAt: Date.now() } }));
      })
      .catch(() => {});
  }, [setPrsCacheMap]);

  /// Session-scoped fetches: per-session git status + stash count. All
  /// cache-gated on mount — switching to a session whose cache is still
  /// fresh skips the round-trip entirely. Background polling (5s) and the
  /// `files:modified` listener keep caches warm. Conflicts always refresh
  /// on mount because they drive a critical UI signal (red ring on the
  /// Conflicts chip) and are cheap.
  useEffect(() => {
    const now = Date.now();
    const headerEntry = gitHeaderMap[sessionId];
    if (!headerEntry || now - headerEntry.fetchedAt > SESSION_GIT_TTL_MS) refreshHeader();
    const mergeEntry = pendingMergeMap[sessionId];
    if (!mergeEntry || now - mergeEntry.fetchedAt > SESSION_GIT_TTL_MS) refreshPendingMerge();
    const stashEntry = stashCountMap[sessionId];
    if (!stashEntry || now - stashEntry.fetchedAt > STASH_CACHE_TTL_MS) refreshStashCount();
    refreshConflicts(sessionId);

    const unlisten = subscribe("files:modified", () => {
      refreshHeader();
      refreshConflicts(sessionId);
      refreshPendingMerge();
      refreshStashCount();
    });
    const unlistenCtl = onCtlDomainChanged("git", sessionId, () => {
      refreshConflicts(sessionId);
      refreshPendingMerge();
      refreshStashCount();
    });
    const id = setInterval(() => {
      refreshHeader();
      refreshPendingMerge();
    }, 5000);
    return () => { unlisten(); unlistenCtl(); clearInterval(id); };
    // Cache atoms intentionally omitted from deps: read for the staleness
    // gate but the effect must not re-run on every cache mutation (would
    // create a refresh loop).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshHeader, refreshConflicts, refreshPendingMerge, refreshStashCount, sessionId]);

  const currentPrSignal = prSignalMap[sessionId];

  /// One rule for mount, signal change and the 10 s check: Claude Code's status
  /// line signals PR changes, the 60 s age in `shouldRefreshPr` is the fallback.
  useEffect(() => {
    const check = () => {
      if (shouldRefreshPr(prInfoMapRef.current[sessionId], prSignalMapRef.current[sessionId], Date.now())) {
        void refreshPrInfo(sessionId);
      }
    };
    check();
    const id = setInterval(check, 10_000);
    return () => clearInterval(id);
  }, [sessionId, currentPrSignal, refreshPrInfo]);

  /// Workspace-scoped fetch: `gh pr list` is a network round-trip, so it's
  /// keyed by workspaceId (not sessionId), cached for PRS_CACHE_TTL_MS, and
  /// polled at a relaxed 60s. Switching session within the same workspace
  /// reads the cache directly — no spinner, no network.
  useEffect(() => {
    if (!workspaceId) return;
    const cached = prsCacheMap[workspaceId];
    if (!cached || Date.now() - cached.fetchedAt > PRS_CACHE_TTL_MS) {
      refreshPrsList(workspaceId);
    }
    const id = setInterval(() => refreshPrsList(workspaceId), 60_000);
    return () => clearInterval(id);
    // prsCacheMap intentionally omitted: same reason as above — we read it
    // for the staleness gate but the effect must not re-run on every cache
    // mutation (would create a refresh loop).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspaceId, refreshPrsList]);

  const workspaceSessionIds = (workspaces.find((w) => w.id === workspaceId)?.sessions ?? [])
    .map((s) => s.id)
    .join(",");

  useEffect(() => {
    if (!workspaceId) return;
    loadLocalBranches(workspaceId, { fresh: true })
      .then((rows) => setBranchesCache((prev) => ({ ...prev, [workspaceId]: rows })))
      .catch(() => {});
  }, [workspaceId, workspaceSessionIds, setBranchesCache]);

  useEffect(() => {
    if (pollRef.current) { clearInterval(pollRef.current); pollRef.current = null; }
    if (prInfoNumber === undefined || prInfoState !== "OPEN") return;
    const tick = () => {
      const read = ++lastChecksRead;
      invoke<PrChecks | null>("poll_pr_checks", { sessionId })
        .then((result) => {
          if (isSessionClosed(sessionId) || read < (answeredChecksRead.get(sessionId) ?? 0)) return;
          answeredChecksRead.set(sessionId, read);
          setPrChecksMap((prev) => {
            if (result) return { ...prev, [sessionId]: { ...prev[sessionId], [result.pr_number]: result } };
            const { [sessionId]: _removed, ...rest } = prev;
            return rest;
          });
        })
        .catch(() => {});
    };
    tick();
    pollRef.current = setInterval(tick, 20000);
    return () => { if (pollRef.current) clearInterval(pollRef.current); };
  }, [prInfoNumber, prInfoState, sessionId, setPrChecksMap]);

  /// Routes the user to the Conflicts chip with the given file pre-selected.
  /// Replaces the legacy `openConflictsTab` flow now that conflicts live in
  /// a chip rather than a document tab.
  function handleRouteToConflictChip(path: string) {
    setSelectedConflictMap((prev) => ({ ...prev, [sessionId]: path }));
    setChipMode("conflicts");
  }

  async function handleCleanupSession() {
    if (!workspaceId) {
      addToast({ message: "Cleanup failed", description: "No workspace bound to this session", type: "error" });
      return;
    }
    try {
      const res = await invoke<{ deleted: boolean; warnings: string[]; archived_plans_path: string | null }>(
        "cleanup_merged_session",
        { sessionId },
      );
      await transitionAfterCleanup({
        deletedSessionId: sessionId,
        workspaceId,
        warnings: res.warnings,
        archivedPlansPath: res.archived_plans_path,
      });
    } catch (e) {
      addToast({ message: "Cleanup failed", description: String(e), type: "error" });
    }
  }

  async function handleCompleteMerge() {
    if (completing) return;
    setCompleting(true);
    try {
      await invoke<string>("complete_pending_merge", { sessionId });
      addToast({ message: "Merge", description: "Merge commit created", type: "success" });
      refreshPendingMerge();
      refreshGit(sessionId);
    } catch (e) {
      addToast({ message: "Merge failed", description: String(e), type: "error" });
    } finally {
      setCompleting(false);
    }
  }

  void triggerMergeSignal;

  useEffect(() => {
    function onOpenFirst(ev: Event) {
      const detail = (ev as CustomEvent<{ path: string }>).detail;
      if (detail?.path) handleRouteToConflictChip(detail.path);
      else if (conflictedFiles[0]) handleRouteToConflictChip(conflictedFiles[0]);
    }
    document.addEventListener("nergal:open-first-conflict", onOpenFirst);
    return () => document.removeEventListener("nergal:open-first-conflict", onOpenFirst);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [conflictedFiles]);

  async function handleInitGit() {
    if (!workspaceId || initializingGit) return;
    setInitializingGit(true);
    try {
      await invoke("init_git_repo", { workspaceId });
      const fresh = await invoke<Workspace[]>("get_workspaces");
      setWorkspaces(fresh);
      addToast({ message: "Git initialized", description: "Git features are now enabled.", type: "success" });
      refreshGit(sessionId);
    } catch (err) {
      addToast({ message: "git init failed", description: String(err), type: "error" });
    } finally {
      setInitializingGit(false);
    }
  }

  async function submitRenameBranch() {
    const name = branchInput.trim();
    setRenamingBranch(false);
    if (!name || name === branch) return;
    try {
      await invoke("git_rename_branch", { sessionId, newName: name });
      setGitHeaderMap((prev) => {
        const entry = prev[sessionId];
        return entry ? { ...prev, [sessionId]: { ...entry, branch: name } } : prev;
      });
      addToast({ message: "Branch renamed", description: name, type: "success" });
      refreshGit(sessionId);
    } catch (err) {
      addToast({ message: "Rename failed", description: String(err), type: "error" });
    }
  }

  if (!workspaceIsGit) {
    return (
      <div className="flex h-full items-center justify-center">
        <div className="flex max-w-xs flex-col items-center gap-3 px-4 text-center">
          <GitBranch size={24} className="text-muted-foreground/40" />
          <span className="text-[11px] text-muted-foreground">
            This workspace is not a git repository. Sessions share the directory and Git, Ship and Merge are disabled.
          </span>
          <button
            onClick={() => void handleInitGit()}
            disabled={initializingGit}
            className="flex h-6 items-center gap-1.5 rounded bg-primary px-3 text-[11px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:opacity-50"
          >
            {initializingGit ? <PulseDots count={1} dotClassName="size-1" /> : <GitBranch size={10} />}
            Init git
          </button>
        </div>
      </div>
    );
  }

  return (
    <div ref={rootRef} tabIndex={-1} className="flex h-full flex-col outline-none">
      <div className="group flex shrink-0 items-center gap-2 border-b border-border/50 px-3 py-1.5">
        <GitBranch size={12} className="text-muted-foreground" />
        {renamingBranch ? (
          <input
            type="text"
            value={branchInput}
            autoFocus
            onChange={(e) => setBranchInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") { e.preventDefault(); void submitRenameBranch(); }
              if (e.key === "Escape") { e.preventDefault(); setRenamingBranch(false); }
            }}
            onBlur={() => setRenamingBranch(false)}
            className="h-5 min-w-0 flex-1 rounded border border-border/50 bg-background px-1.5 font-mono text-[11px] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-primary"
          />
        ) : (
          <>
            <span className="text-[11px] font-medium text-foreground/80 font-mono truncate">
              {branch || <span className="text-muted-foreground/40">…</span>}
            </span>
            {branch && (
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      type="button"
                      aria-label="Rename branch"
                      onClick={() => { setBranchInput(branch); setRenamingBranch(true); }}
                      className="hidden size-4 shrink-0 items-center justify-center rounded text-muted-foreground/70 hover:bg-secondary hover:text-foreground transition-colors group-hover:flex"
                    />
                  }
                >
                  <Pencil size={9} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Rename branch (local only — remote and PR keep their name)</TooltipContent>
              </Tooltip>
            )}
          </>
        )}
        {ahead > 0 && <span className="text-[10px] text-green-400">+{ahead} ahead</span>}
        {prInfo && (
          <>
            <span className={`text-[10px] px-1.5 py-0.5 rounded ${
              prInfo.state === "OPEN" ? "bg-green-500/15 text-green-400" : "bg-purple-500/15 text-purple-400"
            }`}>
              PR #{prInfo.number}
            </span>
            {ciChecks && ciChecks.total > 0 && <CiBadge checks={ciChecks} />}
            <button
              type="button"
              onClick={() => {
                openShell(prInfo.url).catch((err) => console.error("[pr] open github failed:", err));
              }}
              className="text-muted-foreground hover:text-foreground"
              aria-label="Open on GitHub"
            >
              <ExternalLink size={10} />
            </button>
          </>
        )}
        <Tooltip>
          <TooltipTrigger
            render={
              <button
                onClick={() => expandGitZen(sessionId)}
                className="ml-auto flex h-5 items-center gap-1 rounded text-muted-foreground hover:text-foreground hover:bg-secondary px-1.5 transition-colors"
              />
            }
          >
            <Maximize2 size={10} />
            <span className="flex items-center gap-0.5">
              <Kbd keys="ctrl+space" />
              <Kbd keys="0" />
            </span>
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">Expand to Zen mode</TooltipContent>
        </Tooltip>
      </div>

      {pendingMerge && conflictedFiles.length === 0 && (
        <div className="shrink-0 flex items-center gap-2 border-b border-border/50 bg-green-500/10 px-3 py-1.5">
          <Check size={12} className="shrink-0 text-green-400" />
          <span className="flex-1 min-w-0 text-[11px] text-green-300">In-progress merge ready to finish (creates a local merge commit).</span>
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  onClick={handleCompleteMerge}
                  disabled={completing}
                  className="ml-2 shrink-0 flex h-6 items-center gap-1.5 rounded bg-green-500/20 px-2.5 text-[10px] font-medium text-green-300 hover:bg-green-500/30 transition-colors disabled:opacity-50"
                />
              }
            >
              {completing ? <PulseDots count={1} className="mr-0.5" dotClassName="size-1" /> : null}
              Finish merge <Kbd keys="ctrl+space" /><Kbd keys="m" className="ml-0.5" />
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">Creates a merge commit locally. No push.</TooltipContent>
          </Tooltip>
        </div>
      )}

      {prInfo && prInfo.state !== "OPEN" && (
        <div className="shrink-0 flex items-center gap-2 border-b border-border/50 bg-purple-500/10 px-3 py-1.5">
          <Check size={12} className="shrink-0 text-purple-400" />
          <span className="flex-1 min-w-0 text-[11px] text-purple-300">
            PR #{prInfo.number} is {prInfo.state.toLowerCase()}. Cleanup will delete this session, its worktree, branch and plan files.
          </span>
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  onClick={handleCleanupSession}
                  className="ml-2 shrink-0 flex h-6 items-center gap-1.5 rounded bg-purple-500/20 px-2.5 text-[10px] font-medium text-purple-300 hover:bg-purple-500/30 transition-colors"
                />
              }
            >
              Cleanup session
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">Permanently deletes the session — irreversible</TooltipContent>
          </Tooltip>
        </div>
      )}

      <ChipStrip
        active={chipMode}
        conflictCount={conflictedFiles.length}
        prCount={prCount}
        stashCount={stashCount}
        branchCount={branchCount}
        onSelect={setChipMode}
      />

      <div className="flex-1 overflow-hidden">
        {chipMode === "files" && <FilesChip sessionId={sessionId} ahead={ahead} />}
        {chipMode === "history" && <HistoryChip sessionId={sessionId} />}
        {chipMode === "stashes" && <StashesChip sessionId={sessionId} />}
        {chipMode === "prs" && <PrsChip sessionId={sessionId} workspaceId={workspaceId} />}
        {chipMode === "conflicts" && <ConflictsChip sessionId={sessionId} />}
        {chipMode === "branches" && <BranchesChip sessionId={sessionId} workspaceId={workspaceId} />}
      </div>
    </div>
  );
}

function CiBadge({ checks }: { checks: PrChecks }) {
  if (checks.failing > 0) {
    return (
      <Tooltip>
        <TooltipTrigger render={<span className="flex items-center gap-0.5 text-[10px] text-red-400" />}>
          <AlertTriangle size={10} /> {checks.failing}/{checks.total}
        </TooltipTrigger>
        <TooltipContent side="bottom" className="text-[10px]">{`${checks.failing} failing / ${checks.total} total`}</TooltipContent>
      </Tooltip>
    );
  }
  if (checks.pending > 0) {
    return (
      <Tooltip>
        <TooltipTrigger render={<span className="flex items-center gap-0.5 text-[10px] text-yellow-400" />}>
          <CircleDashed size={10} className="animate-spin" /> {checks.pending}
        </TooltipTrigger>
        <TooltipContent side="bottom" className="text-[10px]">{`${checks.pending} pending`}</TooltipContent>
      </Tooltip>
    );
  }
  if (checks.passing > 0) {
    return (
      <Tooltip>
        <TooltipTrigger render={<span className="flex items-center gap-0.5 text-[10px] text-green-400" />}>
          <Check size={10} /> {checks.passing}
        </TooltipTrigger>
        <TooltipContent side="bottom" className="text-[10px]">{`${checks.passing} checks passing`}</TooltipContent>
      </Tooltip>
    );
  }
  return null;
}
