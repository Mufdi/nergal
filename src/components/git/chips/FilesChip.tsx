import { useState, useEffect, useCallback, useRef } from "react";
import { invoke, subscribe } from "@/lib/tauri";
import { onCtlDomainChanged } from "@/lib/ctl/domainSubscribe";
import { useSetAtom, useAtomValue } from "jotai";
import { chipKeysActive } from "@/lib/gitChipKeys";
import { isButtonByKeyboard } from "@/lib/keyboardFocus";
import { fileName } from "@/lib/fileName";
import { focusZoneAtom } from "@/stores/shortcuts";
import { refreshGitInfoAtom } from "@/stores/git";
import { worktreeRevisionMapAtom } from "@/stores/files";
import { triggerShipAtom } from "@/stores/ship";
import { markFeatureUsed } from "@/stores/onboarding";
import { toastsAtom } from "@/stores/toast";
import { openZenModeAtom, zenModeAtom, zenActiveZoneAtom, prZenAtom } from "@/stores/zenMode";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { Textarea } from "@/components/ui/textarea";
import { Kbd } from "@/components/ui/kbd";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import { DiffView } from "@/components/plan/DiffView";
import { withHiddenMarks } from "@/components/diff/HiddenChars";
import { ViewedMarkIcon } from "@/components/diff/DiffHeader";
import { listState, markOf, viewedFilesMapAtom, type ViewedState } from "@/stores/viewedFiles";
import { useViewedFiles } from "@/hooks/useViewedFiles";
import {
  Plus,
  Minus,
  ChevronUp,
  ChevronDown,
  ChevronRight,
  Rocket,
  Upload,
} from "lucide-react";
import { ShortcutKbd } from "@/components/ui/ShortcutKbd";

interface ChangedFile {
  path: string;
  status: string;
  old_path?: string;
}

interface GitFullStatus {
  staged: ChangedFile[];
  unstaged: ChangedFile[];
  untracked: string[];
}

const STATUS_COLORS: Record<string, string> = {
  Create: "text-green-400",
  Edit: "text-orange-400",
  Delete: "text-red-400",
  Rename: "text-blue-400",
};

const STATUS_LETTERS: Record<string, string> = {
  Create: "A",
  Edit: "M",
  Delete: "D",
  Rename: "R",
};

interface FilesChipProps {
  sessionId: string;
  ahead: number;
  /// Set to `true` for the FilesChip rendered inside Zen's sidebar. The chip
  /// underneath (in the regular GitPanel) is still mounted while Zen overlays
  /// the screen — without this signal, both copies' window-level keydown
  /// listeners would fire on `j`/`k`/Space and fight DiffView's chunk nav.
  inZen?: boolean;
}

export function FilesChip({ sessionId, ahead, inZen = false }: FilesChipProps) {
  const [status, setStatus] = useState<GitFullStatus>({ staged: [], unstaged: [], untracked: [] });
  const [commitMsg, setCommitMsg] = useState("");
  const [committing, setCommitting] = useState(false);
  const [creatingPr] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [expandedFile, setExpandedFile] = useState<string | null>(null);
  const refreshGit = useSetAtom(refreshGitInfoAtom);
  const triggerShip = useSetAtom(triggerShipAtom);
  const addToast = useSetAtom(toastsAtom);
  const openZenMode = useSetAtom(openZenModeAtom);
  const zenState = useAtomValue(zenModeAtom);
  const conflictsZen = useAtomValue(conflictsZenOpenAtom);
  const prZen = useAtomValue(prZenAtom);
  const zenZone = useAtomValue(zenActiveZoneAtom);
  const anyZenOpen = zenState.open || conflictsZen || prZen !== null;
  // The Zen sidebar copy fires keys only when the user has switched the Zen
  // zone to "sidebar" (via Alt+→ or click). The non-Zen copy fires only when
  // no Zen overlay is up and the panel zone holds focus. Result: at most one
  // FilesChip listener is active at any time.
  const focusZone = useAtomValue(focusZoneAtom);
  const listenerActive = chipKeysActive({ inZen, anyZenOpen, zenZone, focusZone });

  const allFiles = [
    ...status.staged.map((f) => f.path),
    ...status.unstaged.map((f) => f.path),
    ...status.untracked,
  ];

  useViewedFiles(sessionId, allFiles, status);
  const viewedMarks = useAtomValue(viewedFilesMapAtom)[sessionId];
  const viewedState = (path: string) => listState(markOf(viewedMarks, path));

  type NavEntry = { path: string; group: "staged" | "unstaged" | "untracked" };
  const flatNav: NavEntry[] = [
    ...status.staged.map((f) => ({ path: f.path, group: "staged" as const })),
    ...status.unstaged.map((f) => ({ path: f.path, group: "unstaged" as const })),
    ...status.untracked.map((p) => ({ path: p, group: "untracked" as const })),
  ];
  const [fileCursor, setFileCursor] = useState(0);
  useEffect(() => {
    if (fileCursor >= flatNav.length) setFileCursor(Math.max(0, flatNav.length - 1));
  }, [fileCursor, flatNav.length]);

  const refresh = useCallback(() => {
    invoke<GitFullStatus>("get_git_status", { sessionId })
      .then((s) => { setStatus(s); setError(null); })
      .catch((err: unknown) => setError(String(err)));
  }, [sessionId]);

  useEffect(() => {
    refresh();
    const unlisten = subscribe("files:modified", () => refresh());
    const unlistenCtl = onCtlDomainChanged("git", sessionId, refresh);
    const id = setInterval(() => { if (!committing) refresh(); }, 10000);
    return () => { unlisten(); unlistenCtl(); clearInterval(id); };
  }, [refresh, committing, sessionId]);

  const worktreeRevision = useAtomValue(worktreeRevisionMapAtom)[sessionId];
  const readRevisionRef = useRef(worktreeRevision);
  useEffect(() => {
    if (readRevisionRef.current === worktreeRevision) return;
    readRevisionRef.current = worktreeRevision;
    refresh();
  }, [worktreeRevision, refresh]);

  function handleStageFile(path: string) {
    invoke("git_stage_file", { sessionId, path }).then(refresh).catch(() => {});
  }

  function handleUnstageFile(path: string) {
    invoke("git_unstage_file", { sessionId, path }).then(refresh).catch(() => {});
  }

  function handleStageAll() {
    invoke("git_stage_all", { sessionId }).then(refresh).catch(() => {});
  }

  function handleUnstageAll() {
    invoke("git_unstage_all", { sessionId }).then(refresh).catch(() => {});
  }

  function handleCommit() {
    if (!commitMsg.trim() || status.staged.length === 0) return;
    setCommitting(true);
    invoke<string>("git_commit", { sessionId, message: commitMsg.trim() })
      .then(() => {
        setCommitMsg("");
        refreshGit(sessionId);
        refresh();
      })
      .catch((err: unknown) => setError(String(err)))
      .finally(() => setCommitting(false));
  }

  function handleShip(inlineMessage?: string | null) {
    triggerShip({ tick: Date.now(), sessionId, inlineMessage: inlineMessage ?? null });
    markFeatureUsed("ship-session");
  }

  function handlePush() {
    if (ahead === 0) {
      addToast({ message: "Push", description: "Nothing to push", type: "info" });
      return;
    }
    invoke("git_push", { sessionId })
      .then(() => { addToast({ message: "Push", description: "Pushed to remote", type: "success" }); refreshGit(sessionId); refresh(); })
      .catch((err: unknown) => addToast({ message: "Push failed", description: String(err), type: "error" }));
  }

  // Hold allFiles in a ref so the keyboard listener's onKey closure (which
  // only re-binds on listenerActive change, not on every status refresh) can
  // read the FRESH list at keystroke time. Without this, the first Zen open
  // after mount fires with an empty file list because the listener captured
  // the closure during the initial render before refresh() resolved.
  const allFilesRef = useRef<string[]>([]);
  allFilesRef.current = allFiles;

  function openZen(filePath: string) {
    openZenMode({ filePath, sessionId, files: allFilesRef.current });
  }

  function toggleFileDiff(path: string) {
    setExpandedFile((prev) => (prev === path ? null : path));
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLTextAreaElement>) {
    if (e.key === "Enter" && e.shiftKey && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      const msg = commitMsg.trim();
      handleShip(msg && status.staged.length > 0 ? msg : null);
      return;
    }
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      handleCommit();
    }
  }

  // List nav: ↑/↓ + j/k move, Space toggles stage, Enter opens Zen.
  //
  // We hold flatNav + fileCursor in refs and read them inside the handler so
  // the closure never goes stale. Without this, pressing Space stages a file
  // (which moves it from `unstaged` → `staged` without changing flatNav.length
  // or fileCursor); the deps wouldn't change, the effect wouldn't re-run, and
  // the next Space saw the OLD entry.group="unstaged" and called stage on an
  // already-staged file (silent no-op). The user's "Space gets stuck until I
  // press an arrow" was exactly that stale-closure path.
  //
  // The non-Zen instance bails out while a Zen overlay is open so the in-Zen
  // copy owns keystrokes; otherwise both listeners fight DiffView's chunk nav
  // and `j`/`k` slide the file cursor instead of moving between hunks.
  const flatNavRef = useRef(flatNav);
  flatNavRef.current = flatNav;
  const fileCursorRef = useRef(fileCursor);
  fileCursorRef.current = fileCursor;
  useEffect(() => {
    if (!listenerActive) return;
    function onKey(e: KeyboardEvent) {
      if (document.querySelector('[data-slot="dialog-content"]')) return;
      const flat = flatNavRef.current;
      if (flat.length === 0) return;
      const target = e.target as HTMLElement | null;
      const inField = target?.tagName === "INPUT"
        || target?.tagName === "TEXTAREA"
        || !!target?.closest(".cm-editor")
        || target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
      if (e.code === "ArrowDown" || e.code === "KeyJ") {
        e.preventDefault();
        setFileCursor((i) => (i + 1) % flat.length);
        return;
      }
      if (e.code === "ArrowUp" || e.code === "KeyK") {
        e.preventDefault();
        setFileCursor((i) => (i - 1 + flat.length) % flat.length);
        return;
      }
      if ((e.code === "Space" || e.code === "Enter") && isButtonByKeyboard(target)) return;
      if (e.code === "Space") {
        e.preventDefault();
        const entry = flat[fileCursorRef.current];
        if (!entry) return;
        if (entry.group === "staged") handleUnstageFile(entry.path);
        else handleStageFile(entry.path);
        return;
      }
      if (e.code === "Enter") {
        const entry = flat[fileCursorRef.current];
        if (!entry) return;
        e.preventDefault();
        openZen(entry.path);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [listenerActive]);

  const canCommit = status.staged.length > 0 && commitMsg.trim().length > 0 && !committing;
  const canPushOrShip = ahead > 0 || status.staged.length > 0;

  return (
    <div className="flex h-full flex-col">
      {error && (
        <div className="shrink-0 border-b border-border/50 px-3 py-1">
          <span className="text-[10px] text-red-400">{error}</span>
        </div>
      )}

      <div className="min-h-0 flex-1 overflow-y-auto">
        <FileSection
          title="Staged"
          count={status.staged.length}
          action={status.staged.length > 0 ? { label: "Unstage all", icon: <ChevronDown size={10} />, onClick: handleUnstageAll } : undefined}
        >
          {status.staged.map((f, i) => (
            <FileRow
              key={f.path}
              path={f.path}
              status={f.status}
              oldPath={f.old_path}
              viewed={viewedState(f.path)}
              actionIcon={<Minus size={10} />}
              actionLabel="Unstage"
              expanded={expandedFile === f.path}
              isCursor={fileCursor === i}
              onAction={() => handleUnstageFile(f.path)}
              onToggleDiff={() => toggleFileDiff(f.path)}
              onOpenZen={() => openZen(f.path)}
              onCursor={() => setFileCursor(i)}
              sessionId={sessionId}
            />
          ))}
        </FileSection>

        <FileSection
          title="Changes"
          count={status.unstaged.length}
          action={status.unstaged.length > 0 ? { label: "Stage all", icon: <ChevronUp size={10} />, onClick: handleStageAll } : undefined}
        >
          {status.unstaged.map((f, i) => {
            const navIdx = status.staged.length + i;
            return (
              <FileRow
                key={f.path}
                path={f.path}
                status={f.status}
                viewed={viewedState(f.path)}
                actionIcon={<Plus size={10} />}
                actionLabel="Stage"
                expanded={expandedFile === f.path}
                isCursor={fileCursor === navIdx}
                onAction={() => handleStageFile(f.path)}
                onToggleDiff={() => toggleFileDiff(f.path)}
                onOpenZen={() => openZen(f.path)}
                onCursor={() => setFileCursor(navIdx)}
                sessionId={sessionId}
              />
            );
          })}
        </FileSection>

        {status.untracked.length > 0 && (
          <FileSection title="Untracked" count={status.untracked.length}>
            {status.untracked.map((path, i) => {
              const navIdx = status.staged.length + status.unstaged.length + i;
              return (
                <FileRow
                  key={path}
                  path={path}
                  status="Create"
                  viewed={viewedState(path)}
                  actionIcon={<Plus size={10} />}
                  actionLabel="Stage"
                  expanded={expandedFile === path}
                  isCursor={fileCursor === navIdx}
                  onAction={() => handleStageFile(path)}
                  onToggleDiff={() => toggleFileDiff(path)}
                  onOpenZen={() => openZen(path)}
                  onCursor={() => setFileCursor(navIdx)}
                  sessionId={sessionId}
                />
              );
            })}
          </FileSection>
        )}
      </div>

      {flatNav.length > 0 && (
        <HintBar>
          <Hint keys={["arrowup", "arrowdown", "j", "k"]}>move</Hint>
          <Hint keys="space">stage</Hint>
          <Hint keys="enter">open</Hint>
        </HintBar>
      )}

      <div className="shrink-0 border-t border-border/50 p-2">
        <Textarea
          data-git-commit-textarea
          value={commitMsg}
          onChange={(e) => setCommitMsg(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Commit message…"
          className="mb-2 h-16 resize-none rounded border-border/50 bg-background font-mono text-[11px] leading-relaxed placeholder:text-[10px] focus-visible:ring-1"
          spellCheck={false}
        />
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            onClick={handleCommit}
            disabled={!canCommit}
            className={`flex h-6 flex-1 items-center justify-center gap-1.5 rounded text-[11px] font-medium transition-colors ${
              canCommit
                ? "bg-primary text-primary-foreground hover:bg-primary/90"
                : "bg-secondary text-muted-foreground cursor-not-allowed"
            }`}
          >
            {committing ? "Committing..." : `Commit (${status.staged.length})`}
            {canCommit && <Kbd keys="ctrl+enter" tone="onPrimary" />}
          </button>
          {canPushOrShip && (
            <button
              onClick={handlePush}
              className="flex h-6 items-center gap-1.5 rounded border border-border/50 px-2 text-[10px] text-muted-foreground hover:text-foreground hover:bg-secondary transition-colors"
            >
              <Upload size={10} /> Push <ShortcutKbd action="push-session" />
            </button>
          )}
          {canPushOrShip && (
            <button
              onClick={() => handleShip(commitMsg.trim() || null)}
              disabled={creatingPr}
              className="flex h-6 items-center gap-1.5 rounded bg-green-500/15 px-2 text-[10px] font-medium text-green-400 hover:bg-green-500/25 transition-colors"
            >
              <Rocket size={10} /> Ship <ShortcutKbd action="ship-session" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

function FileSection({
  title,
  count,
  action,
  children,
}: {
  title: string;
  count: number;
  action?: { label: string; icon: React.ReactNode; onClick: () => void };
  children: React.ReactNode;
}) {
  return (
    <div className="border-b border-border/50">
      <div className="flex items-center justify-between px-3 py-1">
        <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
          {title} ({count})
        </span>
        {action && (
          <button
            onClick={action.onClick}
            className="flex items-center gap-0.5 text-[10px] text-muted-foreground hover:text-foreground transition-colors"
          >
            {action.icon}
            {action.label}
          </button>
        )}
      </div>
      {children}
    </div>
  );
}

function FileRow({
  path,
  status,
  oldPath,
  viewed,
  actionIcon,
  actionLabel,
  expanded,
  isCursor,
  onAction,
  onToggleDiff,
  onOpenZen,
  onCursor,
  sessionId,
}: {
  path: string;
  status: string;
  oldPath?: string;
  viewed: ViewedState;
  actionIcon: React.ReactNode;
  actionLabel: string;
  expanded: boolean;
  isCursor?: boolean;
  onAction: () => void;
  onToggleDiff: () => void;
  onOpenZen: () => void;
  onCursor?: () => void;
  sessionId: string;
}) {
  const filename = fileName(path);
  const color = STATUS_COLORS[status] ?? "text-muted-foreground";
  const letter = STATUS_LETTERS[status] ?? "?";

  return (
    <div>
      <div
        ref={(el) => { if (el && isCursor) el.scrollIntoView({ block: "nearest" }); }}
        onMouseEnter={onCursor}
        className={`group flex items-center gap-1 px-3 py-0.5 transition-colors ${
          isCursor ? "bg-orange-500/15 border-l-2 border-l-orange-500" : "hover:bg-secondary/30 border-l-2 border-l-transparent"
        }`}
      >
        <button
          onClick={onToggleDiff}
          className="flex size-3 shrink-0 items-center justify-center text-muted-foreground/50"
        >
          <ChevronRight size={8} className={`transition-transform ${expanded ? "rotate-90" : ""}`} />
        </button>
        <span className={`shrink-0 font-mono text-[10px] font-bold w-3 ${color}`}>{letter}</span>
        <Tooltip>
          <TooltipTrigger
            render={
              <button
                onClick={onOpenZen}
                className={`min-w-0 flex-1 truncate text-left text-[11px] hover:text-foreground transition-colors ${
                  viewed === "viewed" ? "text-muted-foreground" : "text-foreground/80"
                }`}
              />
            }
          >
            {withHiddenMarks(filename)}
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">{withHiddenMarks(oldPath ? `${oldPath} → ${path}` : path)}</TooltipContent>
        </Tooltip>
        <ViewedMarkIcon state={viewed} />
        <button
          onClick={onAction}
          className="flex size-4 shrink-0 items-center justify-center rounded opacity-0 transition-opacity group-hover:opacity-100 hover:bg-secondary text-muted-foreground hover:text-foreground"
          aria-label={actionLabel}
        >
          {actionIcon}
        </button>
      </div>
      {expanded && (
        <div className="mx-2 mb-1 flex max-h-64 flex-col overflow-hidden rounded border border-border/30">
          <DiffView filePath={path} sessionId={sessionId} onOpenZen={onOpenZen} />
        </div>
      )}
    </div>
  );
}
