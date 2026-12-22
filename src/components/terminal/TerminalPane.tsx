import { useEffect, useRef } from "react";
import { TriangleAlert } from "lucide-react";
import { atom, useAtomValue, useSetAtom } from "jotai";
import type { Pane } from "@/lib/paneLayout";
import { workspacesAtom, sessionLaunchModeAtom, freshSessionsAtom } from "@/stores/workspace";
import { configAtom } from "@/stores/config";
import { focusZoneAtom } from "@/stores/shortcuts";
import { focusPaneAction } from "@/stores/panes";
import { confirmAndDeleteSession, deleteSessionWithGraceAction } from "@/stores/pendingDeletes";
import { launchAndConsume } from "@/lib/launchMode";
import { posixQuote } from "@/lib/shellQuote";
import { cn } from "@/lib/utils";
import { useFocusPulse } from "@/hooks/useFocusPulse";
import { Button } from "@/components/ui/button";
import { spawnEnvShells } from "@/stores/quake";
import { queuedLaunchIdsAtom } from "@/stores/restoreQueue";
import { PulseDots } from "@/components/ui/PulseDots";
import { NergalMark } from "@/components/layout/NergalLogo";
import * as terminalService from "./terminalService";
import { paneFrameClass, paneFrameDrawn, paneShowsAccent } from "./paneFrameClass";
import { TermProgressBar, paneTerminalKey } from "./TerminalProgressBar";
import { paneLabel } from "@/lib/paneLabel";
import { paneLabelParts } from "@/lib/paneLabelText";
import { terminalTitleAtomFor } from "@/stores/terminalTitles";
import { SessionIndicator } from "@/components/session/SessionIndicator";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

interface TerminalPaneProps {
  pane: Pane;
  index: number;
  focused: boolean;
  multiPane: boolean;
  fullscreen: boolean;
}

const NO_TITLE_ATOM = atom<string | null>(null);

export function TerminalPane({ pane, index, focused, multiPane, fullscreen }: TerminalPaneProps) {
  const workspaces = useAtomValue(workspacesAtom);
  const launchModes = useAtomValue(sessionLaunchModeAtom);
  const rawTitle = useAtomValue(pane.sessionId ? terminalTitleAtomFor(pane.sessionId) : NO_TITLE_ATOM);
  const waiting = useAtomValue(queuedLaunchIdsAtom).has(pane.sessionId ?? "");
  const freshSessions = useAtomValue(freshSessionsAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const pulseEnabled = useAtomValue(configAtom).panel_focus_pulse;
  const setFocusZone = useSetAtom(focusZoneAtom);
  const setFreshSessions = useSetAtom(freshSessionsAtom);
  const focusPane = useSetAtom(focusPaneAction);
  const deleteWithGrace = useSetAtom(deleteSessionWithGraceAction);
  const hostRef = useRef<HTMLDivElement>(null);
  const deleteButtonRef = useRef<HTMLButtonElement>(null);

  const sessionId = pane.sessionId;
  const workspace = sessionId
    ? workspaces.find((w) => w.sessions.some((s) => s.id === sessionId)) ?? null
    : null;
  const session = workspace?.sessions.find((s) => s.id === sessionId) ?? null;
  const zoneFocused = focusZone === "terminal";
  const pulsing = useFocusPulse(focused && zoneFocused);

  useEffect(() => {
    terminalService.setPaneHost(pane.id, hostRef.current);
    return () => terminalService.setPaneHost(pane.id, null);
  }, [pane.id]);

  const launchModesRef = useRef(launchModes);
  launchModesRef.current = launchModes;
  const freshSessionsRef = useRef(freshSessions);
  freshSessionsRef.current = freshSessions;
  const envShellsRef = useRef(session?.env_shells);
  envShellsRef.current = session?.env_shells;

  const repoPath = workspace?.repo_path ?? null;
  const cwd = session ? (session.worktree_path ?? repoPath) : null;
  const sessionStatus = session?.status ?? null;
  const sessionPendingDelete = session?.worktree_pending_delete ?? false;

  const shellId = pane.shellId;
  useEffect(() => {
    if (shellId === undefined) return;
    void terminalService.showShellInPane(pane.id, shellId);
  }, [pane.id, shellId]);

  useEffect(() => {
    if (shellId !== undefined) return;
    if (!sessionId || cwd === null || repoPath === null) {
      terminalService.clearPane(pane.id);
      return;
    }
    if (sessionStatus === "completed" || sessionPendingDelete) {
      terminalService.clearPane(pane.id);
      return;
    }

    const fresh = freshSessionsRef.current;
    const { mode, nextFresh } = launchAndConsume(sessionId, launchModesRef.current, fresh);
    if (nextFresh.size !== fresh.size) {
      setFreshSessions((prev) => {
        if (!prev.has(sessionId)) return prev;
        const next = new Set(prev);
        next.delete(sessionId);
        return next;
      });
    }

    void terminalService.showInPane(pane.id, sessionId, cwd, mode);

    // Re-open after restart: seed the quake tabs from the persisted defs,
    // pre-filled (the quake spawns lazily on view; Enter re-runs). Fresh
    // sessions were already seeded auto-run by the creation flow, which
    // makes this a no-op for them.
    const envShells = envShellsRef.current;
    if (envShells?.length) {
      spawnEnvShells(sessionId, cwd, repoPath, envShells, false);
    }
  }, [pane.id, shellId, sessionId, cwd, repoPath, sessionStatus, sessionPendingDelete, setFreshSessions]);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const observer = new ResizeObserver(() => {
      requestAnimationFrame(() => terminalService.fitPane(pane.id));
    });
    observer.observe(host);
    return () => observer.disconnect();
  }, [pane.id]);

  const pendingSession = session?.worktree_pending_delete ? session : null;
  const pendingSessionId = pendingSession?.id ?? null;
  useEffect(() => {
    if (pendingSessionId !== null && focused && zoneFocused) {
      deleteButtonRef.current?.focus();
    }
  }, [pendingSessionId, focused, zoneFocused]);

  function finishDelete() {
    if (!pendingSession) return Promise.resolve();
    return confirmAndDeleteSession(pendingSession, deleteWithGrace);
  }

  const labelTextRef = useRef<HTMLSpanElement>(null);
  const labelTitleRef = useRef<HTMLSpanElement>(null);
  const parts = paneLabelParts(pane, session?.name ?? null, rawTitle);
  const label = paneLabel({
    text: parts.name,
    frameDrawn: paneFrameDrawn(multiPane, fullscreen),
    accent: paneShowsAccent({ focused, zoneFocused, pulseEnabled, pulsing }),
  });

  const hasAnySessions = workspaces.some((ws) => ws.sessions.length > 0);

  return (
    <div
      className="relative h-full w-full"
      data-pane-id={pane.id}
      onMouseDown={() => {
        focusPane(index);
        setFocusZone("terminal");
        // Setting the atom is a no-op when the zone was already "terminal",
        // so the focus-restoring effect wouldn't re-fire. Force a focus pass
        // here so a click on a non-canvas region (padding/gap/empty state)
        // still drags the hidden textarea back as the active element.
        terminalService.focusActive();
      }}
    >
      {/* Before the label in DOM order so the pill paints over the bar at equal z-index. */}
      <TermProgressBar
        termKey={paneTerminalKey(pane)}
        className={cn("absolute inset-x-0 z-10", paneFrameDrawn(multiPane, fullscreen) ? "top-0" : "bottom-0")}
      />
      {label.visible && (
        <div
          data-pane-label
          data-accent={label.tone === "primary" ? "" : undefined}
          className={cn(
            "absolute top-0 left-1/2 z-10 flex h-4 max-w-[calc(100%-1.5rem)] -translate-x-1/2 select-none items-center rounded-b-sm px-2 text-[11px] font-medium leading-4 transition-colors duration-200",
            label.tone === "primary" ? "bg-primary text-primary-foreground" : "bg-secondary text-foreground",
          )}
        >
          {session && (
            <span className="flex shrink-0 rounded-full bg-terminal-surface p-px">
              <SessionIndicator sessionId={session.id} sessionStatus={session.status} size="xs" />
            </span>
          )}
          <Tooltip
            onOpenChange={(open, details) => {
              const el = labelTextRef.current;
              if (open && el && el.scrollWidth <= el.clientWidth) details.cancel();
            }}
          >
            <TooltipTrigger render={<span ref={labelTextRef} className={cn("min-w-0 truncate", session && "ml-1.5")} />}>{label.text}</TooltipTrigger>
            <TooltipContent side="bottom" positionerClassName="z-[70]">
              {label.text}
            </TooltipContent>
          </Tooltip>
          {parts.title && (
            <Tooltip
              onOpenChange={(open, details) => {
                const el = labelTitleRef.current;
                if (open && el && el.scrollWidth <= el.clientWidth) details.cancel();
              }}
            >
              <TooltipTrigger render={<span className="min-w-0 flex-[1_1_0px] overflow-hidden" />}>
                <span ref={labelTitleRef} className="ml-1.5 block truncate text-[10px] opacity-70">
                  {parts.title}
                </span>
              </TooltipTrigger>
              <TooltipContent side="bottom" positionerClassName="z-[70]">
                {parts.title}
              </TooltipContent>
            </Tooltip>
          )}
        </div>
      )}
      <div
        className={cn(
          paneFrameClass({ focused, zoneFocused, pulseEnabled, pulsing, multiPane, fullscreen }),
          "h-full w-full",
        )}
      >
        <div ref={hostRef} className="relative h-full w-full">
          {pendingSession && (
            <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 px-8 text-center">
              <TriangleAlert className="size-5 text-yellow-500" />
              <p className="max-w-md text-[12px] text-terminal-foreground/70">
                This worktree was partly deleted. Press Delete to finish. If it fails again, run:
              </p>
              <code className="max-w-md select-text break-all rounded bg-muted/50 px-2 py-1 text-[11px]">
                sudo rm -rf {posixQuote(pendingSession.worktree_path ?? "")}
              </code>
              <p className="text-[12px] text-terminal-foreground/70">Then press Delete.</p>
              <Button
                ref={deleteButtonRef}
                type="button"
                variant="destructive"
                size="sm"
                onClick={() => void finishDelete()}
                className="focus:border-destructive/40 focus:ring-2 focus:ring-inset focus:ring-destructive/40"
              >
                Delete
              </Button>
            </div>
          )}
          {waiting && (
            <div role="status" className="absolute inset-0 flex items-center justify-center gap-2">
              <span className="text-xs text-terminal-foreground/70">Waiting to resume</span>
              <PulseDots count={3} className="text-terminal-foreground/70" />
            </div>
          )}
          {shellId === undefined && (!hasAnySessions || !sessionId) && (
            <div className="flex h-full flex-col items-center justify-center gap-6 select-none">
              <NergalMark className="h-[min(70%,420px)] w-auto" />
              <span className="text-[11px] text-terminal-foreground/40">Select or create a session</span>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
