import { useEffect, useState, useCallback, useRef } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { chipKeysActive } from "@/lib/gitChipKeys";
import { focusZoneAtom } from "@/stores/shortcuts";
import { invoke } from "@/lib/tauri";
import { open as openShell } from "@tauri-apps/plugin-shell";
import type { GitInfo, PrSummary } from "@/stores/git";
import {
  prsCacheMapAtom,
  PRS_CACHE_TTL_MS,
  activePrInChipMapAtom,
  gitInfoMapAtom,
  prAnnotationsKey,
  prOpenBusyMapAtom,
  prefetchPrDiffAtom,
  refreshGitInfoAtom,
} from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import { owningSession, usePrBranchOpen } from "@/components/git/prBranchSession";
import { PrViewer } from "@/components/git/PrViewer";
import { Kbd } from "@/components/ui/kbd";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import { zenModeAtom, prZenAtom } from "@/stores/zenMode";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import {
  ChevronLeft,
  GitPullRequest,
  ExternalLink,
} from "lucide-react";

/// Long enough that holding an arrow key does not request every row it passes.
const PREFETCH_DELAY_MS = 200;

interface PrsChipProps {
  sessionId: string;
  workspaceId: string | null;
}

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

function summaryToData(workspaceId: string, pr: PrSummary): PrTabData {
  return {
    workspaceId,
    prNumber: pr.number,
    title: pr.title,
    state: pr.state,
    url: pr.url,
    baseRefName: pr.base_ref_name,
    headRefName: pr.head_ref_name,
    updatedAt: pr.updated_at,
  };
}

export function PrsChip({ sessionId: _sessionId, workspaceId }: PrsChipProps) {
  const prsCacheMap = useAtomValue(prsCacheMapAtom);
  const setPrsCacheMap = useSetAtom(prsCacheMapAtom);
  const activePrInChipMap = useAtomValue(activePrInChipMapAtom);
  const setActivePrInChipMap = useSetAtom(activePrInChipMapAtom);
  /// Read PRs straight from the workspace-scoped cache. GitPanel is the
  /// canonical owner of the fetch loop (60s polling + on-mount); this chip
  /// is a pure consumer that revalidates on its own mount when the cache is
  /// either absent or older than the TTL. No spinner unless the cache is
  /// completely empty.
  const cached = workspaceId ? prsCacheMap[workspaceId] : null;
  const prs: PrSummary[] = cached?.data ?? [];
  const loading = !cached;
  // A number, not a row: each refresh sorts the list again, and `O` must not move to another PR.
  const [cursor, setCursor] = useState<number | null>(null);
  const cursorRow = useRef(0);
  const cursorIndex = prs.findIndex((p) => p.number === cursor);
  const cursorPr: PrSummary | undefined =
    prs[cursorIndex >= 0 ? cursorIndex : Math.min(cursorRow.current, prs.length - 1)];
  /// Selected PR rehydrated from a workspace-scoped atom: switching to
  /// another chip and back, or reopening the panel, restores whichever PR
  /// the user was viewing. The `selectedPrFileAtom` (per-PR) remembers
  /// which file was open inside that PR, so file selection is preserved
  /// transitively. Set to `null` only when the user explicitly hits
  /// Backspace / "All PRs".
  const persistedPrNumber = workspaceId ? activePrInChipMap[workspaceId] ?? null : null;
  const selected: PrSummary | null = persistedPrNumber !== null
    ? prs.find((p) => p.number === persistedPrNumber) ?? null
    : null;
  const setSelected = useCallback((pr: PrSummary | null) => {
    if (!workspaceId) return;
    setActivePrInChipMap((prev) => ({ ...prev, [workspaceId]: pr?.number ?? null }));
  }, [workspaceId, setActivePrInChipMap]);
  /// One-shot flag: PrsChip's Enter on a PR row sets `selected` *and* asks
  /// the viewer to open its file picker on mount. Cleared when the user goes
  /// back to the PR list. Without this flag the viewer always defaulted to
  /// the first file, which the user found surprising — they expect to pick.
  /// Not persisted across chip switches: the picker should only auto-open on
  /// fresh Enter, not on chip-restore.
  const [openPickerOnSelect, setOpenPickerOnSelect] = useState(false);
  const zenState = useAtomValue(zenModeAtom);
  const conflictsZen = useAtomValue(conflictsZenOpenAtom);
  const prZen = useAtomValue(prZenAtom);
  const setPrZen = useSetAtom(prZenAtom);
  // PRs chip never lives in Zen — bail when any overlay is open so j/k
  // doesn't slide the (hidden) picker cursor while the user navigates Zen.
  const focusZone = useAtomValue(focusZoneAtom);
  const listenerActive = chipKeysActive({
    inZen: false,
    anyZenOpen: zenState.open || conflictsZen || prZen !== null,
    zenZone: "",
    focusZone,
  });

  // leader 0 routes here when chipMode === "prs" (see shortcuts.ts).
  // Open PR Zen with the currently-selected PR; the cursor PR is the
  // fallback when the user pressed the shortcut from the picker without
  // picking a row first.
  useEffect(() => {
    function onExpand(ev: Event) {
      const detail = (ev as CustomEvent<{ workspaceId: string }>).detail;
      if (!detail || detail.workspaceId !== workspaceId) return;
      const target = selected ?? cursorPr ?? null;
      if (!target || !workspaceId) return;
      setPrZen(summaryToData(workspaceId, target));
    }
    document.addEventListener("nergal:expand-zen-pr", onExpand);
    return () => document.removeEventListener("nergal:expand-zen-pr", onExpand);
  }, [workspaceId, selected, cursorPr, setPrZen]);

  /// Revalidate on mount only when the cache is absent or stale. GitPanel's
  /// own workspace effect keeps the cache fresh in the background; this
  /// fallback covers the case where the user enters the chip after a long
  /// idle period.
  const refresh = useCallback((wsId: string) => {
    invoke<PrSummary[]>("list_prs", { workspaceId: wsId })
      .then((rows) => {
        setPrsCacheMap((prev) => ({ ...prev, [wsId]: { data: rows, fetchedAt: Date.now() } }));
      })
      .catch(() => {});
  }, [setPrsCacheMap]);

  useEffect(() => {
    if (!workspaceId) return;
    const entry = prsCacheMap[workspaceId];
    if (!entry || Date.now() - entry.fetchedAt > PRS_CACHE_TTL_MS) {
      refresh(workspaceId);
    }
    // prsCacheMap intentionally omitted: read for the staleness gate, must
    // not retrigger this effect on every cache mutation.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspaceId, refresh]);

  useEffect(() => {
    if (!cursorPr) return;
    cursorRow.current = prs.indexOf(cursorPr);
    if (cursorPr.number !== cursor) setCursor(cursorPr.number);
  }, [prs, cursorPr, cursor]);

  // Backspace in viewer mode returns to picker. Captured at window level
  // because the viewer's scrollRef has tabIndex=-1 and handles its own keys.
  useEffect(() => {
    if (!selected) return;
    if (!listenerActive) return;
    function onKey(e: KeyboardEvent) {
      const target = e.target as HTMLElement | null;
      const inField = target?.tagName === "INPUT"
        || target?.tagName === "TEXTAREA"
        || !!target?.closest?.("[data-pr-draft]")
        || !!target?.closest(".cm-editor")
        || target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      if (e.code === "Backspace" && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        setSelected(null);
        setOpenPickerOnSelect(false);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selected, listenerActive]);

  if (!workspaceId) {
    return (
      <div className="flex h-full items-center justify-center">
        <span className="text-[10px] text-muted-foreground">No workspace bound to this session</span>
      </div>
    );
  }

  if (loading) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 px-6">
        <ProgressBar className="max-w-32" />
        <span className="text-[11px] text-muted-foreground">Loading PRs...</span>
      </div>
    );
  }

  if (selected) {
    return (
      <div className="flex h-full flex-col">
        <div className="flex shrink-0 items-center gap-1.5 border-b border-border/40 bg-secondary/20 px-2 py-1">
          <button
            onClick={() => { setSelected(null); setOpenPickerOnSelect(false); }}
            className="flex h-5 items-center gap-1 rounded text-[10px] text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
          >
            <ChevronLeft size={11} />
            All PRs
            <Kbd keys="backspace" />
          </button>
          <span className="text-[9px] text-muted-foreground/50">·</span>
          <span className="truncate text-[10px] font-mono text-muted-foreground">
            #{selected.number}
          </span>
        </div>
        <div className="flex-1 overflow-hidden">
          <PrViewer data={summaryToData(workspaceId, selected)} defaultPickerOpen={openPickerOnSelect} />
        </div>
      </div>
    );
  }

  if (prs.length === 0) {
    return (
      <div className="flex h-full items-center justify-center px-6">
        <div className="text-center">
          <GitPullRequest size={20} className="mx-auto mb-2 text-muted-foreground/40" />
          <p className="text-[11px] text-muted-foreground/80">No PRs yet</p>
          <p className="mt-1 text-[10px] text-muted-foreground/50">Ship a session to create one</p>
        </div>
      </div>
    );
  }

  // Unmounted under the full view, so closing it reads the session branches again.
  if (prZen !== null) return null;

  return (
    <PrList
      key={workspaceId}
      workspaceId={workspaceId}
      prs={prs}
      cursor={cursorPr ?? prs[0]}
      setCursor={setCursor}
      listenerActive={listenerActive}
      onSelect={(pr) => { setSelected(pr); setOpenPickerOnSelect(true); }}
    />
  );
}

/// A set of requested ids, never an effect on `gitInfoMapAtom`: each read
/// writes that map, so it would read again without end.
function useSessionBranches(workspaceId: string) {
  const sessions = useAtomValue(workspacesAtom).find((w) => w.id === workspaceId)?.sessions;
  const gitInfoMap = useAtomValue(gitInfoMapAtom);
  const refreshGitInfo = useSetAtom(refreshGitInfoAtom);
  const requested = useRef(new Set<string>());
  const [settled, setSettled] = useState<ReadonlySet<string>>(new Set());
  // Closing a tab drops the session from `gitInfoMapAtom` while it stays in the workspace.
  const seen = useRef<Record<string, GitInfo>>({});
  for (const { id } of sessions ?? []) {
    if (gitInfoMap[id]) seen.current[id] = gitInfoMap[id];
  }

  useEffect(() => {
    for (const { id } of sessions ?? []) {
      if (requested.current.has(id)) continue;
      requested.current.add(id);
      void refreshGitInfo(id).finally(() => setSettled((prev) => new Set(prev).add(id)));
    }
  }, [sessions, refreshGitInfo]);

  const waiting = (sessions ?? []).some((s) => !seen.current[s.id] && !settled.has(s.id));
  return { branches: seen.current, waiting };
}

interface PrListProps {
  workspaceId: string;
  prs: PrSummary[];
  cursor: PrSummary;
  setCursor: (prNumber: number) => void;
  listenerActive: boolean;
  onSelect: (pr: PrSummary) => void;
}

function PrList({ workspaceId, prs, cursor, setCursor, listenerActive, onSelect }: PrListProps) {
  const workspaces = useAtomValue(workspacesAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const busy = useAtomValue(prOpenBusyMapAtom);
  const { branches, waiting } = useSessionBranches(workspaceId);
  const openSessionOnBranch = usePrBranchOpen();

  const isOpening = (pr: PrSummary) => busy[prAnnotationsKey(workspaceId, pr.number)] ?? false;
  const lacksSession = (pr: PrSummary) =>
    !waiting && !owningSession(workspaces, workspaceId, pr.head_ref_name, branches, activeSessionId);
  const canOpen = lacksSession(cursor) && !isOpening(cursor);

  const prefetch = useSetAtom(prefetchPrDiffAtom);
  useEffect(() => {
    if (!listenerActive) return;
    const timer = setTimeout(() => void prefetch({ workspaceId, prNumber: cursor.number }), PREFETCH_DELAY_MS);
    return () => clearTimeout(timer);
  }, [listenerActive, workspaceId, cursor.number, prefetch]);

  useEffect(() => {
    if (!listenerActive) return;
    function onKey(e: KeyboardEvent) {
      if (document.querySelector('[data-slot="dialog-content"]')) return;
      const target = e.target as HTMLElement | null;
      const inField = target?.tagName === "INPUT"
        || target?.tagName === "TEXTAREA"
        || !!target?.closest(".cm-editor")
        || target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      if (e.defaultPrevented || appStore.get(leaderPendingAtom)) return;
      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
      if (e.code === "ArrowDown" || e.code === "KeyJ") {
        e.preventDefault();
        setCursor(prs[(prs.indexOf(cursor) + 1) % prs.length].number);
        return;
      }
      if (e.code === "ArrowUp" || e.code === "KeyK") {
        e.preventDefault();
        setCursor(prs[(prs.indexOf(cursor) - 1 + prs.length) % prs.length].number);
        return;
      }
      if (e.code === "KeyO") {
        if (e.repeat || !canOpen) return;
        e.preventDefault();
        void openSessionOnBranch(workspaceId, cursor.number);
        return;
      }
      if (e.code === "Enter") {
        e.preventDefault();
        onSelect(cursor);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [listenerActive, prs, cursor, canOpen, workspaceId, setCursor, onSelect, openSessionOnBranch]);

  return (
    <div className="flex h-full flex-col">
      <div className="flex shrink-0 items-center justify-between border-b border-border/40 px-3 py-1">
        <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
          PRs ({prs.length})
        </span>
      </div>

      <div className="flex-1 overflow-y-auto">
        {prs.map((pr) => {
          const isCursor = cursor === pr;
          return (
            <button
              key={pr.number}
              onMouseEnter={() => setCursor(pr.number)}
              onClick={() => onSelect(pr)}
              ref={(el) => { if (el && isCursor) el.scrollIntoView({ block: "nearest" }); }}
              className={`flex w-full items-center gap-2 px-3 py-1.5 text-left transition-colors border-l-2 ${
                isCursor
                  ? "border-l-orange-500 bg-orange-500/10"
                  : "border-l-transparent hover:bg-secondary/30"
              }`}
            >
              <span className={`shrink-0 rounded px-1.5 py-0.5 font-mono text-[9px] ${
                pr.state === "OPEN"
                  ? "bg-green-500/15 text-green-400"
                  : pr.state === "MERGED"
                  ? "bg-purple-500/15 text-purple-400"
                  : "bg-muted text-muted-foreground"
              }`}>
                #{pr.number}
              </span>
              <span className="min-w-0 flex-1 truncate text-[11px] text-foreground/80">
                {pr.title}
              </span>
              <span className="shrink-0 font-mono text-[9px] text-muted-foreground/60">
                {pr.head_ref_name} → {pr.base_ref_name}
              </span>
              {(isOpening(pr) || lacksSession(pr)) && (
                <span className="shrink-0 rounded bg-secondary px-1.5 text-[9px] text-muted-foreground">
                  {isOpening(pr) ? "Opening…" : "No session"}
                </span>
              )}
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        openShell(pr.url).catch((err) => console.error("[pr] open github failed:", err));
                      }}
                      className="shrink-0 text-muted-foreground/50 hover:text-foreground"
                    />
                  }
                >
                  <ExternalLink size={10} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Open on GitHub</TooltipContent>
              </Tooltip>
            </button>
          );
        })}
      </div>

      <HintBar>
        <Hint keys={["arrowup", "arrowdown", "j", "k"]}>move</Hint>
        <Hint keys="enter">open</Hint>
        {listenerActive && canOpen && <Hint keys="o">open session</Hint>}
        <Hint keys="backspace">back</Hint>
      </HintBar>
    </div>
  );
}
