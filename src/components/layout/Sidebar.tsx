import { useState, useEffect, useLayoutEffect, useRef, useCallback } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { configAtom } from "@/stores/config";
import { useFocusPulse } from "@/hooks/useFocusPulse";
import { confirm as swalConfirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { Pencil, Pin, Trash2 } from "lucide-react";
import { TextInputDialog } from "@/components/ui/TextInputDialog";
import {
  confirmAndDeleteSession,
  deleteSessionWithGraceAction,
  deleteWorkspaceWithGraceAction,
} from "@/stores/pendingDeletes";
import { workspaceDefaultPinsMapAtom, loadWorkspaceDefaultPinsAtom } from "@/stores/pinnedNotes";
import {
  addAndPlaceSessionAction,
  moveSessionToTabAction,
  openSessionAction,
} from "@/stores/sessionPlacement";
import {
  openPlacement,
  SIDEBAR_SELECTED_SESSION_SELECTOR,
  type SessionPlacement,
} from "@/lib/sessionOpenIntent";
import { measurePaneCapacity } from "@/components/terminal/paneRoom";
import { focusZoneAtom, previousNonTerminalZoneAtom, triggerResumeSessionAtom, triggerNewSessionAtom, triggerAddWorkspaceAtom, triggerMergeAtom, triggerJumpToProjectAtom, sidebarSelectedIdxAtom, focusedWorkspaceIdAtom, sidebarKeyboardEntryAtom } from "@/stores/shortcuts";
import {
  classifySidebarEntry,
  hintWidthBand,
  nextHintsArmed,
  sidebarRowHints,
  type SidebarHintMode,
} from "@/lib/sidebarHints";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import {
  workspacesAtom,
  activeSessionIdAtom,
  sessionLaunchModeAtom,
  freshSessionsAtom,
  activeSessionAtom,
  expandedWorkspaceIdsAtom,
  selectedWorkspaceIdAtom,
  type Workspace,
  type Session,
  type LaunchOptions,
  type EnvShellDef,
} from "@/stores/workspace";
import { spawnEnvShells } from "@/stores/quake";
import { openTabAction } from "@/stores/rightPanel";
import { appStore } from "@/stores/jotaiStore";
import { consumeCounterSignal, consumeJumpSignal } from "@/stores/shortcutSignals";
import { toastsAtom } from "@/stores/toast";
import { bootstrapPromptAtom } from "@/stores/obsidian";
import { restoreLayoutOnce } from "@/stores/layoutPersistence";
import { SessionRow } from "@/components/session/SessionRow";
import { SessionIndicator } from "@/components/session/SessionIndicator";
import { ProjectPickerModal } from "@/components/session/ProjectPickerModal";
import { AgentPickerModal } from "@/components/session/AgentPickerModal";
import type { AvailableAgent } from "@/lib/types";
import { invoke } from "@/lib/tauri";
import { open } from "@tauri-apps/plugin-dialog";
import * as terminalService from "@/components/terminal/terminalService";
import { TasksIsland } from "@/components/tasks/TasksIsland";
import { NergalLogo, NergalN } from "@/components/layout/NergalLogo";
import { canDeleteSession } from "@/lib/sessionDelete";
import {
  Tooltip,
  TooltipProvider,
  TooltipTrigger,
  TooltipContent,
} from "@/components/ui/tooltip";

interface SidebarProps {
  collapsed: boolean;
}

export function Sidebar({ collapsed }: SidebarProps) {
  const setFocusZone = useSetAtom(focusZoneAtom);
  const setPreviousZone = useSetAtom(previousNonTerminalZoneAtom);
  const sidebarSelectedIdx = useAtomValue(sidebarSelectedIdxAtom);
  const setSidebarSelectedIdx = useSetAtom(sidebarSelectedIdxAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const isActive = focusZone === "sidebar";
  const config = useAtomValue(configAtom);
  const isPulsing = useFocusPulse(isActive);
  const showAccent = config.panel_focus_pulse ? isPulsing : isActive;
  const borderClass = showAccent ? "border-primary" : "border-border";
  const dotGridClass = config.sidebar_dot_grid ? "nergal-dot-grid" : "";

  const [hintsArmed, setHintsArmed] = useState(false);
  const [widthBand, setWidthBand] = useState<SidebarHintMode>("hidden");
  const prevZoneRef = useRef(focusZone);

  useEffect(() => {
    const prevZone = prevZoneRef.current;
    if (prevZone === focusZone) return;
    prevZoneRef.current = focusZone;
    const entry = classifySidebarEntry({
      prevZone,
      nextZone: focusZone,
      keyboardSignal: appStore.get(sidebarKeyboardEntryAtom),
    });
    if (entry !== "none") setHintsArmed((prev) => nextHintsArmed(prev, entry));
    appStore.set(sidebarKeyboardEntryAtom, false);
  }, [focusZone]);

  const observerRef = useRef<ResizeObserver | null>(null);
  const cardRef = useCallback((node: HTMLDivElement | null) => {
    observerRef.current?.disconnect();
    observerRef.current = null;
    if (!node) return;
    setWidthBand(hintWidthBand(node.getBoundingClientRect().width));
    const observer = new ResizeObserver((entries) => {
      setWidthBand(hintWidthBand(entries[0]?.contentRect.width ?? 0));
    });
    observer.observe(node);
    observerRef.current = observer;
  }, []);

  const hintMode: SidebarHintMode =
    collapsed || focusZone !== "sidebar" || !hintsArmed ? "hidden" : widthBand;
  const stripVisible = hintMode !== "hidden";

  useLayoutEffect(() => {
    if (!stripVisible) return;
    document
      .querySelector<HTMLElement>("[data-focus-zone='sidebar'] [data-nav-selected='true']")
      ?.scrollIntoView({ block: "nearest" });
  }, [stripVisible]);

  function handleSidebarFocus() {
    appStore.set(sidebarKeyboardEntryAtom, false);
    setFocusZone("sidebar");
    setPreviousZone("sidebar");
    if (sidebarSelectedIdx < 0) setSidebarSelectedIdx(0);
  }

  // Hover-driven shortcuts need a global listener: the user keeps focus in
  // the terminal while hovering a session row, so an onKeyDown bound to the
  // sidebar zone never fires.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (e.key !== "d" && e.key !== "D" && e.key !== "r" && e.key !== "R") return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) return;
      if (target?.closest('[role="menu"]')) return;
      const mouseHovered = document.querySelectorAll<HTMLElement>(
        "[data-focus-zone='sidebar'] [data-nav-item]:hover",
      );
      // The selected-row fallback is only valid while the sidebar is the
      // active zone — `data-nav-selected` persists after the user moves on,
      // and a stale match here would steal "d"/"r" from other panels (a
      // stash drop used to open the delete-session modal, BUG-03 v0.2.0).
      const row =
        mouseHovered[mouseHovered.length - 1] ??
        (appStore.get(focusZoneAtom) === "sidebar"
          ? document.querySelector<HTMLElement>(
              "[data-focus-zone='sidebar'] [data-nav-item][data-nav-selected='true']",
            )
          : null);
      if (!row) return;
      const isDelete = e.key === "d" || e.key === "D";
      const action = isDelete
        ? row.querySelector<HTMLElement>('[aria-label="Delete"]') ??
          row.querySelector<HTMLElement>('[aria-label="Remove workspace"]')
        : row.querySelector<HTMLElement>('[aria-label="Rename"]');
      if (!action) return;
      e.preventDefault();
      e.stopPropagation();
      action.click();
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  function updateSidebarSelection(container: HTMLElement, idx: number) {
    const items = Array.from(container.querySelectorAll<HTMLElement>("[data-nav-item]"));
    for (const item of items) item.removeAttribute("data-nav-selected");
    if (items[idx]) {
      items[idx].setAttribute("data-nav-selected", "true");
      items[idx].scrollIntoView({ block: "nearest" });
    }
    setSidebarSelectedIdx(idx);
  }

  function handleSidebarKeyDown(e: React.KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
    // Radix portals out of the DOM tree but React events still bubble through
    // the React tree to this handler; without this guard, Enter inside a modal
    // would click the hovered sidebar row (BUG-16).
    if (target?.closest('[role="dialog"]')) return;
    if (target?.closest('[role="menu"]')) return;
    // The button's own Enter opens its menu; the highlighted-row click below would open that row too.
    if (e.key === "Enter" && target?.closest('button, [aria-haspopup]')) return;

    const container = e.currentTarget as HTMLElement;

    if (
      e.key === "ArrowUp" ||
      e.key === "ArrowDown" ||
      e.key === "ArrowLeft" ||
      e.key === "ArrowRight" ||
      e.key === "Enter"
    ) {
      setHintsArmed((prev) => nextHintsArmed(prev, "key-in-zone"));
    }

    if (
      e.ctrlKey &&
      !e.shiftKey &&
      !e.altKey &&
      !e.metaKey &&
      (e.code === "Enter" || e.code === "NumpadEnter")
    ) {
      const row = container.querySelector<HTMLElement>(SIDEBAR_SELECTED_SESSION_SELECTOR);
      if (row) {
        e.preventDefault();
        row.dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: true }));
      }
      return;
    }

    if (e.ctrlKey || e.altKey || e.shiftKey) return;

    const items = Array.from(container.querySelectorAll<HTMLElement>("[data-nav-item]"));
    if (items.length === 0) return;

    const idx = sidebarSelectedIdx;
    const selectedItem = idx >= 0 && idx < items.length ? items[idx] : null;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      updateSidebarSelection(container, idx === -1 ? 0 : Math.min(idx + 1, items.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      updateSidebarSelection(container, idx === -1 ? items.length - 1 : Math.max(idx - 1, 0));
    } else if (e.key === "ArrowRight" && selectedItem?.dataset.navExpanded === "false") {
      e.preventDefault();
      selectedItem.click();
    } else if (e.key === "ArrowLeft" && selectedItem?.dataset.navExpanded === "true") {
      e.preventDefault();
      selectedItem.click();
    } else if (e.key === "Enter") {
      const highlighted = container.querySelector<HTMLElement>("[data-nav-selected='true']");
      if (highlighted) {
        e.preventDefault();
        highlighted.click();
      }
    }
  }

  return (
    <div className="flex h-full flex-col outline-none" tabIndex={-1} data-focus-zone="sidebar" onMouseDown={handleSidebarFocus} onKeyDown={handleSidebarKeyDown}>
      {collapsed ? (
        <CollapsedSidebar />
      ) : (
        <div className="flex min-h-0 flex-1 flex-col gap-1">
          {/* `min-h-0` lets the workspaces card shrink below its content
              height — without it, a sidebar with many sessions grows past
              the viewport and pushes TasksIsland off-screen instead of
              activating the inner overflow-y-auto. */}
          <div className={`flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border-2 ${borderClass} bg-card ${dotGridClass} nergal-panel-focus`}>
            <div className="flex h-20 shrink-0 items-center px-3 pt-2">
              <NergalLogo />
            </div>

            <div className="flex-1 overflow-y-auto">
              <WorkspacesView />
            </div>

            <div ref={cardRef} className="shrink-0">
              {hintMode !== "hidden" && (
                <HintBar>
                  {sidebarRowHints().map((hint) => (
                    <Hint key={hint.label} keys={hint.keys}>
                      {hintMode === "full" ? hint.label : null}
                    </Hint>
                  ))}
                </HintBar>
              )}
            </div>
          </div>

          <TasksIsland />
        </div>
      )}

      {/* Always render WorkspacesView hidden when collapsed so the AgentPickerModal still mounts */}
      {collapsed && (
        <div className="hidden">
          <WorkspacesView />
        </div>
      )}
    </div>
  );
}

// Maps the nergal "rename" action to the per-agent slash command sent into
// the live PTY. Returning `null` means nergal should only persist the new
// name in its own DB without poking the agent's TUI (used for OpenCode,
// which only supports rename via a Ctrl+R modal that's not safe to drive
// by injecting keystrokes mid-session).
function renameCommandFor(agentId: string): string | null {
  switch (agentId) {
    case "claude-code":
    case "codex":
      return "/rename";
    case "pi":
      return "/name";
    case "opencode":
    default:
      return null;
  }
}

/// Rename + delete shared by the expanded SessionRow callbacks and the
/// collapsed-sidebar hover popover, so both surfaces stay in lockstep.
function useSessionActions() {
  const setWorkspaces = useSetAtom(workspacesAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const deleteWithGrace = useSetAtom(deleteSessionWithGraceAction);

  function renameSession(session: Session, newName: string) {
    invoke("rename_session", { sessionId: session.id, name: newName })
      .then(() => {
        if (terminalService.hasTerminal(session.id)) {
          const cmd = renameCommandFor(session.agent_id ?? "claude-code");
          if (cmd) {
            terminalService.writeToSession(session.id, `${cmd} ${newName}\r`).catch(() => {});
          }
        }
        setWorkspaces((prev) =>
          prev.map((w) => ({
            ...w,
            sessions: w.sessions.map((sess) =>
              sess.id === session.id ? { ...sess, name: newName } : sess,
            ),
          })),
        );
        setFocusZone("terminal");
        requestAnimationFrame(() => terminalService.focusActive());
      })
      .catch(() => {});
  }

  function deleteSession(session: Session) {
    return confirmAndDeleteSession(session, deleteWithGrace);
  }

  return { renameSession, deleteSession };
}

function CollapsedSidebar() {
  const workspaces = useAtomValue(workspacesAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const setActiveSessionId = useSetAtom(activeSessionIdAtom);
  const openSession = useSetAtom(openSessionAction);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const isActive = focusZone === "sidebar";
  const config = useAtomValue(configAtom);
  const isPulsing = useFocusPulse(isActive);
  const showAccent = config.panel_focus_pulse ? isPulsing : isActive;
  const borderClass = showAccent ? "border-primary" : "border-border";
  const dotGridClass = config.sidebar_dot_grid ? "nergal-dot-grid" : "";
  const { renameSession, deleteSession } = useSessionActions();
  const [renameTarget, setRenameTarget] = useState<Session | null>(null);

  const sessionsWithWs = workspaces.flatMap((w) =>
    w.sessions
      .filter((s) => s.status !== "completed")
      .map((s) => ({ session: s, workspace: w }))
  );

  return (
    <TooltipProvider delay={0}>
    <div className={`flex h-full w-full flex-col items-center gap-0.5 rounded-lg border-2 ${borderClass} bg-card ${dotGridClass} py-1 nergal-panel-focus`}>
      <div className="mb-2 mt-1 flex shrink-0 items-center justify-center px-1.5">
        <NergalN size={20} />
      </div>
      {sessionsWithWs.map(({ session: s, workspace }) => (
        <Tooltip key={s.id}>
          <TooltipTrigger
            onClick={(e) => {
              if (openPlacement(e) !== "beside") {
                setActiveSessionId(s.id);
                return;
              }
              const result = openSession({ sessionId: s.id, placement: "beside", capacity: measurePaneCapacity() });
              if (result === "no-room") return;
              setFocusZone("terminal");
              requestAnimationFrame(() => terminalService.focusActive());
            }}
            className={`flex size-4 items-center justify-center rounded transition-colors ${
              s.id === activeSessionId ? "bg-secondary" : "hover:bg-secondary/50"
            }`}
          >
            <SessionIndicator sessionId={s.id} sessionStatus={s.status} size="md" />
          </TooltipTrigger>
          <TooltipContent side="right" className="p-0" sideOffset={4}>
            <div className="px-2.5 py-1.5">
              <p className="text-[9px] text-muted-foreground">{workspace.name}</p>
              <div className="flex items-center gap-1.5">
                <p className="text-[11px] font-medium">{s.name}</p>
                <button
                  type="button"
                  aria-label="Rename"
                  onClick={() => setRenameTarget(s)}
                  className="flex size-4 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                >
                  <Pencil className="size-2.5" />
                </button>
                {canDeleteSession(s, workspace) && (
                  <button
                    type="button"
                    aria-label="Delete"
                    onClick={() => void deleteSession(s)}
                    className="flex size-4 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-red-400 transition-colors"
                  >
                    <Trash2 className="size-2.5" />
                  </button>
                )}
              </div>
            </div>
          </TooltipContent>
        </Tooltip>
      ))}
    </div>
    <TextInputDialog
      open={renameTarget !== null}
      onOpenChange={(o) => { if (!o) setRenameTarget(null); }}
      title="Rename session"
      initialValue={renameTarget?.name ?? ""}
      confirmLabel="Rename"
      onSubmit={(name) => {
        if (renameTarget && name !== renameTarget.name) renameSession(renameTarget, name);
      }}
    />
    </TooltipProvider>
  );
}

function WorkspacesView() {
  const { renameSession, deleteSession } = useSessionActions();
  const deleteWorkspaceWithGrace = useSetAtom(deleteWorkspaceWithGraceAction);
  const workspaces = useAtomValue(workspacesAtom);
  const setWorkspaces = useSetAtom(workspacesAtom);
  const addToast = useSetAtom(toastsAtom);
  // Reorder mode is an explicit toggle (button next to "+"): only then do rows
  // show a grab handle and accept drag. Keeping the handle out of the default
  // view avoids the hover affordance shifting the workspace name sideways.
  const [reorderMode, setReorderMode] = useState(false);
  // Drag state for the indicator/opacity; the live values during a gesture are
  // mirrored in refs so the window pointer handlers don't read stale closures.
  const [dragSrcIdx, setDragSrcIdx] = useState<number | null>(null);
  const [dropTargetIdx, setDropTargetIdx] = useState<number | null>(null);
  const dragSrcRef = useRef<number | null>(null);
  const dropSlotRef = useRef<number | null>(null);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const setActiveSessionId = useSetAtom(activeSessionIdAtom);
  const setLaunchMode = useSetAtom(sessionLaunchModeAtom);
  const freshSessions = useAtomValue(freshSessionsAtom);
  const addAndPlaceSession = useSetAtom(addAndPlaceSessionAction);
  const openSession = useSetAtom(openSessionAction);
  const moveSessionToTab = useSetAtom(moveSessionToTabAction);
  const expandedFromAtom = useAtomValue(expandedWorkspaceIdsAtom);
  const setExpandedAtom = useSetAtom(expandedWorkspaceIdsAtom);
  const openTab = useSetAtom(openTabAction);
  const setBootstrapPrompt = useSetAtom(bootstrapPromptAtom);
  const triggerMergeSignal = useAtomValue(triggerMergeAtom);
  const expandedIds = expandedFromAtom ?? new Set<string>();
  const setExpandedIds = (updater: Set<string> | ((prev: Set<string>) => Set<string>)) => {
    setExpandedAtom((prev) => {
      const current = prev ?? new Set<string>();
      return typeof updater === "function" ? updater(current) : updater;
    });
  };
  const [addingSessionFor, setAddingSessionFor] = useState<string | null>(null);
  const [newSessionName, setNewSessionName] = useState("");

  const [projectPickerOpen, setProjectPickerOpen] = useState(false);
  const [agentPicker, setAgentPicker] = useState<
    | { workspaceId: string; sessionName: string; agents: AvailableAgent[]; defaultId: string | null }
    | null
  >(null);
  const triggerResumeId = useAtomValue(triggerResumeSessionAtom);
  const setTriggerResume = useSetAtom(triggerResumeSessionAtom);
  const triggerNewSession = useAtomValue(triggerNewSessionAtom);
  const triggerAddWorkspace = useAtomValue(triggerAddWorkspaceAtom);
  const jumpToProject = useAtomValue(triggerJumpToProjectAtom);
  const setFocusZoneDirect = useSetAtom(focusZoneAtom);
  const setSidebarIdxDirect = useSetAtom(sidebarSelectedIdxAtom);
  const focusedWorkspaceId = useAtomValue(focusedWorkspaceIdAtom);
  const setFocusedWorkspaceId = useSetAtom(focusedWorkspaceIdAtom);
  const workspaceDefaultPins = useAtomValue(workspaceDefaultPinsMapAtom);
  const loadWorkspaceDefaultPins = useSetAtom(loadWorkspaceDefaultPinsAtom);
  const setSelectedWorkspaceId = useSetAtom(selectedWorkspaceIdAtom);
  const focusZone = useAtomValue(focusZoneAtom);

  // Numbers follow focus: clear the focused-workspace override as soon as the
  // user leaves the sidebar without picking anything.
  useEffect(() => {
    if (focusZone !== "sidebar" && focusedWorkspaceId) {
      setFocusedWorkspaceId(null);
    }
  }, [focusZone, focusedWorkspaceId, setFocusedWorkspaceId]);

  // Load per-workspace default pinned notes for the sidebar pin badge; re-load
  // when the workspace set changes (new/removed workspace).
  useEffect(() => {
    void loadWorkspaceDefaultPins();
  }, [loadWorkspaceDefaultPins, workspaces.length]);

  useEffect(() => {
    if (!triggerResumeId) return;
    for (const ws of workspaces) {
      const session = ws.sessions.find((s) => s.id === triggerResumeId);
      if (session) {
        setLaunchMode((prev) => ({ ...prev, [session.id]: "continue" }));
        setActiveSessionId(session.id);
        setFocusZoneDirect("terminal");
        setTriggerResume(null);
        return;
      }
    }
    setTriggerResume(null);
  }, [triggerResumeId]);

  useEffect(() => {
    if (!consumeCounterSignal(appStore, triggerNewSessionAtom, workspaces.length > 0)) return;
    if (workspaces.length === 1) {
      setAddingSessionFor(workspaces[0].id);
    } else {
      setProjectPickerOpen(true);
    }
  }, [triggerNewSession, workspaces.length]);

  useEffect(() => {
    if (consumeCounterSignal(appStore, triggerAddWorkspaceAtom)) void handleAddWorkspace();
  }, [triggerAddWorkspace]);

  // Merge entry point moved to GitPanel — it owns both the visible button
  // and the leader m shortcut handler.
  void triggerMergeSignal;

  const activeSession = useAtomValue(activeSessionAtom);
  void activeSession;

  useEffect(() => {
    invoke<Workspace[]>("get_workspaces")
      .then((ws) => {
        setWorkspaces(ws);
        // Initialize only on first hydration — a subsequent re-mount (e.g.
        // sidebar re-expand) keeps whatever the user toggled.
        if (ws.length > 0 && expandedFromAtom === null) {
          setExpandedAtom(new Set([ws[0].id]));
        }
        void restoreLayoutOnce(ws);
      })
      .catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const index = consumeJumpSignal(appStore, workspaces.length);
    if (index === null) return;
    const ws = workspaces[index];
    if (!ws) return;
    setExpandedIds((prev) => {
      const next = new Set(prev);
      next.add(ws.id);
      return next;
    });
    if (appStore.get(focusZoneAtom) !== "sidebar") appStore.set(sidebarKeyboardEntryAtom, true);
    setFocusZoneDirect("sidebar");
    // Move shortcut numbers onto this workspace until the user picks a session
    // or leaves the sidebar (handled by the focus-zone effect above).
    setFocusedWorkspaceId(ws.id);
    setSelectedWorkspaceId(ws.id);
    requestAnimationFrame(() => {
      const zone = document.querySelector("[data-focus-zone='sidebar']") as HTMLElement | null;
      const el = document.querySelector(`[data-workspace-id="${ws.id}"]`) as HTMLElement | null;
      if (!zone || !el) return;
      const items = Array.from(zone.querySelectorAll<HTMLElement>("[data-nav-item]"));
      for (const item of items) item.removeAttribute("data-nav-selected");
      el.setAttribute("data-nav-selected", "true");
      el.scrollIntoView({ block: "nearest" });
      setSidebarIdxDirect(items.indexOf(el));
      // Focus the sidebar zone (not the button) so arrow keys are handled by handleSidebarKeyDown
      zone.focus();
    });
  }, [jumpToProject.tick, workspaces.length]);

  function toggleWorkspace(id: string) {
    setSelectedWorkspaceId(id);
    setExpandedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  // Pointer-based reorder (native HTML5 drag is unreliable in WebKitGTK). The
  // grab handle starts the gesture; window listeners track the pointer over the
  // rows (via elementFromPoint → the row's data-workspace-id) and resolve a drop
  // slot from the hovered row's vertical midpoint. Per-gesture closures capture
  // the current `workspaces`, so there are no stale-state hazards.
  function beginReorderDrag(e: React.PointerEvent, idx: number) {
    e.preventDefault();
    e.stopPropagation();
    dragSrcRef.current = idx;
    dropSlotRef.current = null;
    setDragSrcIdx(idx);
    setDropTargetIdx(null);
    const snapshot = workspaces;

    const onMove = (ev: PointerEvent) => {
      const row = (document.elementFromPoint(ev.clientX, ev.clientY) as HTMLElement | null)
        ?.closest<HTMLElement>("[data-workspace-id]");
      if (!row) return;
      const overId = row.getAttribute("data-workspace-id");
      const overIdx = snapshot.findIndex((w) => w.id === overId);
      if (overIdx < 0) return;
      const rect = row.getBoundingClientRect();
      const slot = ev.clientY < rect.top + rect.height / 2 ? overIdx : overIdx + 1;
      dropSlotRef.current = slot;
      setDropTargetIdx(slot);
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      const src = dragSrcRef.current;
      const slot = dropSlotRef.current;
      dragSrcRef.current = null;
      dropSlotRef.current = null;
      setDragSrcIdx(null);
      setDropTargetIdx(null);
      if (src === null || slot === null || slot === src || slot === src + 1) return;
      const next = [...snapshot];
      const [moved] = next.splice(src, 1);
      const insertAt = slot > src ? slot - 1 : slot;
      next.splice(insertAt, 0, moved);
      setWorkspaces(next); // optimistic
      invoke("reorder_workspaces", { orderedIds: next.map((w) => w.id) }).catch(() => {
        setWorkspaces(snapshot); // revert
        addToast({ type: "error", message: "Failed to save workspace order" });
      });
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }

  async function handleAddWorkspace() {
    const selected = await open({ directory: true, title: "Select workspace folder" });
    if (!selected) return;
    invoke<Workspace>("create_workspace", { repoPath: selected })
      .then(async (ws) => {
        setWorkspaces((prev) => [...prev, ws]);
        setExpandedIds((prev) => new Set([...prev, ws.id]));
        setSelectedWorkspaceId(ws.id);
        try {
          const probe = await invoke<{
            vault_root: string;
            expected_path: string;
            inherited: boolean;
          } | null>("obsidian_pre_bootstrap", { workspaceId: ws.id });
          if (probe) {
            setBootstrapPrompt({
              workspaceId: ws.id,
              workspaceName: ws.name,
              expectedPath: probe.expected_path,
              inheritedVault: probe.inherited,
            });
          }
        } catch (err) {
          console.warn("[sidebar] obsidian_pre_bootstrap failed:", err);
        }
      })
      .catch((err) => {
        // The backend returns plain strings (e.g. "Not a git repository").
        // Surfacing the error keeps fresh users from staring at a no-op (the
        // dialog closed, the workspace didn't appear, and previously the catch
        // swallowed the reason).
        const message = typeof err === "string" ? err : (err?.message ?? "Failed to add workspace");
        const description = message === "Not a git repository"
          ? `${selected} is not a git repository. Run "git init" inside it first or pick a different folder.`
          : undefined;
        addToast({ type: "error", message: "Could not add workspace", description: description ?? message });
      });
  }

  async function handleDeleteWorkspace(ws: Workspace) {
    const sessionCount = ws.sessions.length;
    const sessionsLine = sessionCount > 0
      ? `<br /><span class="text-muted-foreground text-[11px]">${sessionCount} session${sessionCount === 1 ? "" : "s"} and their worktrees will be removed.</span>`
      : "";
    const ok = await swalConfirm({
      title: "Remove workspace?",
      body: `<strong>${escapeHtml(ws.name)}</strong> will be removed from the sidebar.${sessionsLine}`,
      confirmLabel: "Remove",
      cancelLabel: "Cancel",
      kind: "warning",
      destructive: true,
    });
    if (!ok) return;
    setExpandedIds((prev) => {
      const next = new Set(prev);
      next.delete(ws.id);
      return next;
    });
    deleteWorkspaceWithGrace(ws);
  }

  function handleSessionClick(session: Session, placement: SessionPlacement = "focused") {
    if (session.status === "completed") {
      openTab({ tab: { id: `transcript-${session.id}`, type: "transcript", label: `Transcript: ${session.name}`, data: { sessionId: session.id } }, isPinned: true });
      return;
    }
    // Reopening an idle session always resumes that session's own
    // conversation. The backend (pty.rs) swaps the "continue" sentinel for
    // the stored agent_internal_session_id when one is on the session row,
    // so this resolves to `claude --resume <uuid>` / `pi --session <uuid>` /
    // `codex resume <id>` / `opencode --session <id>`.
    const needsContinue = !freshSessions.has(session.id) && !terminalService.hasTerminal(session.id);
    const result = openSession({ sessionId: session.id, placement, capacity: measurePaneCapacity() });
    if (result === "no-room") return;
    if (needsContinue) setLaunchMode((prev) => ({ ...prev, [session.id]: "continue" }));
    setFocusZoneDirect("terminal");
    requestAnimationFrame(() => terminalService.focusActive());
  }

  async function spawnSession(
    workspaceId: string,
    sessionName: string,
    agentId: string | null,
    launchOptions: LaunchOptions | null,
    envShells: EnvShellDef[] = [],
    placement: SessionPlacement = "focused",
  ) {
    try {
      const session = await invoke<Session>("create_session", {
        workspaceId,
        name: sessionName,
        agentId,
        launchOptions,
        envShells,
      });

      // Auto-run on creation (the re-open path pre-fills instead). Seeding
      // here, before activation, lets TerminalManager's prefill pass skip
      // this session.
      if (session.env_shells?.length) {
        const ws = workspaces.find((w) => w.id === workspaceId);
        const cwd = session.worktree_path ?? ws?.repo_path;
        if (cwd && ws) {
          spawnEnvShells(session.id, cwd, ws.repo_path, session.env_shells, true);
        }
      }

      addAndPlaceSession({ session, placement, capacity: measurePaneCapacity() });
      setAddingSessionFor(null);
      setNewSessionName("");
      setFocusZoneDirect("terminal");
      requestAnimationFrame(() => terminalService.focusActive());
    } catch {
    }
  }

  async function handleCreateSession(workspaceId: string) {
    const sessionName = newSessionName.trim();
    if (!sessionName) return;

    // The picker now opens even with a single installed agent: it's also the
    // launch-options surface (permission mode, skip, startup command), so
    // skipping it would make those unreachable. Enter passes straight
    // through, so the single-agent cost is one keypress.
    let agents: AvailableAgent[] = [];
    try {
      agents = await invoke<AvailableAgent[]>("list_available_agents");
    } catch {
      agents = [];
    }
    const installed = agents.filter((a) => a.installed);
    if (installed.length === 0) {
      // Nothing detected — fall back to the backend's CC default rather than
      // showing an empty modal.
      await spawnSession(workspaceId, sessionName, null, null);
      return;
    }

    const ws = workspaces.find((w) => w.id === workspaceId);
    let defaultId: string | null = null;
    try {
      if (ws?.repo_path) {
        defaultId = await invoke<string>("resolve_default_agent", {
          projectPath: ws.repo_path,
        });
      }
    } catch {
      defaultId = null;
    }

    setAgentPicker({
      workspaceId,
      sessionName,
      agents: installed,
      defaultId,
    });
  }

  return (
    <div className="py-1">
      {/* Sticky inside the workspaces scroll container so the title + add
          button stay visible when the user has enough sessions to overflow. */}
      <div className="sticky top-0 z-10 flex items-center justify-between bg-card px-3 py-1.5">
        <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
          Workspaces
        </span>
        <TooltipProvider delay={0}>
        <div className="flex items-center gap-1">
          {workspaces.length > 1 && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    onClick={() => setReorderMode((v) => !v)}
                    aria-label={reorderMode ? "Done reordering" : "Reorder workspaces"}
                    aria-pressed={reorderMode}
                    className={`flex size-5 items-center justify-center rounded transition-colors ${
                      reorderMode
                        ? "bg-primary/15 text-primary"
                        : "text-muted-foreground hover:text-foreground"
                    }`}
                  />
                }
              >
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                  <polyline points="7 8 4 11 7 14" /><polyline points="17 8 20 11 17 14" />
                  <line x1="4" y1="11" x2="20" y2="11" /><line x1="12" y1="4" x2="12" y2="20" />
                </svg>
              </TooltipTrigger>
              <TooltipContent side="bottom">{reorderMode ? "Done reordering" : "Reorder workspaces"}</TooltipContent>
            </Tooltip>
          )}
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  onClick={handleAddWorkspace}
                  className="flex size-5 items-center justify-center rounded text-muted-foreground hover:text-foreground transition-colors"
                  aria-label="Add workspace"
                />
              }
            >
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M12 5v14" /><path d="M5 12h14" />
              </svg>
            </TooltipTrigger>
            <TooltipContent side="bottom">Add workspace</TooltipContent>
          </Tooltip>
        </div>
        </TooltipProvider>
      </div>

      {(() => {
        // Numbers follow the sidebar-focused workspace first, then fall back
        // to the workspace owning the active session, then the first populated.
        const activeWs = workspaces.find((w) => w.sessions.some((s) => s.id === activeSessionId))
          ?? workspaces.find((w) => w.sessions.length > 0);
        const shortcutWsId = focusZone === "sidebar" && focusedWorkspaceId
          ? focusedWorkspaceId
          : activeWs?.id;
        const rows = workspaces.map((ws, wsIdx) => {
          const isExpanded = expandedIds.has(ws.id);
          const filteredSessions = ws.sessions.filter((s) => s.status !== "completed");
          const isShortcutWorkspace = ws.id === shortcutWsId;
          const nonCompletedSessions = ws.sessions.filter((s) => s.status !== "completed");
          const isBeingDragged = dragSrcIdx === wsIdx;
          // The workspace's DEFAULT pinned notes (Obsidian settings) — surfaced
          // as a pin badge next to the name. Per-session pins show on the
          // session tab, not here.
          const pinnedNotes = workspaceDefaultPins[ws.id] ?? [];
        return (
          <div key={ws.id} className={isBeingDragged ? "opacity-40" : undefined}>
            {/* Drop-slot indicator above this row (visual only — the drop target
                is resolved from the pointer position, not this strip). */}
            <div
              className={`mx-3 h-0.5 rounded-full transition-colors ${reorderMode && dropTargetIdx === wsIdx ? "bg-primary" : "bg-transparent"}`}
            />
            <div
              role="button"
              tabIndex={0}
              data-nav-item
              data-workspace-id={ws.id}
              data-nav-expanded={isExpanded ? "true" : "false"}
              onClick={() => toggleWorkspace(ws.id)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  toggleWorkspace(ws.id);
                }
              }}
              className="group flex w-full items-center gap-1.5 px-3 py-1 text-left hover:bg-secondary/40 transition-colors cursor-pointer"
            >
              {/* Grab handle — shown only in reorder mode so it never shifts the
                  name in the default view. Pointer-down starts the drag. */}
              {reorderMode && (
                <span
                  aria-label="Drag to reorder"
                  onPointerDown={(e) => beginReorderDrag(e, wsIdx)}
                  className="shrink-0 cursor-grab text-muted-foreground/50 hover:text-foreground active:cursor-grabbing touch-none"
                >
                  <svg width="8" height="12" viewBox="0 0 8 12" fill="currentColor">
                    <circle cx="2" cy="2" r="1.2" /><circle cx="6" cy="2" r="1.2" />
                    <circle cx="2" cy="6" r="1.2" /><circle cx="6" cy="6" r="1.2" />
                    <circle cx="2" cy="10" r="1.2" /><circle cx="6" cy="10" r="1.2" />
                  </svg>
                </span>
              )}
              <svg
                width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"
                className={`shrink-0 text-muted-foreground transition-transform ${isExpanded ? "rotate-90" : ""}`}
              >
                <polyline points="9 18 15 12 9 6" />
              </svg>
              <span className="flex-1 truncate text-[11px] font-medium text-foreground/90">
                {ws.name}
              </span>
              {pinnedNotes.length > 0 && (
                <Tooltip>
                  <TooltipTrigger
                    render={
                      <span className="flex shrink-0 items-center text-muted-foreground/70">
                        <Pin className="size-3" />
                      </span>
                    }
                  />
                  <TooltipContent side="top" className="max-w-56 text-[10px]">
                    {pinnedNotes.map((p) => (
                      <div key={p}>{p.split("/").pop()?.replace(/\.md$/i, "") ?? p}</div>
                    ))}
                  </TooltipContent>
                </Tooltip>
              )}
              {!ws.is_git && (
                <Tooltip>
                  <TooltipTrigger
                    render={
                      <span className="shrink-0 rounded bg-amber-500/15 px-1 py-0.5 text-[8px] font-medium uppercase tracking-wider text-amber-400" />
                    }
                  >
                    non-git
                  </TooltipTrigger>
                  <TooltipContent side="top" className="max-w-56 text-[10px]">
                    No git repo here: sessions share this directory (no worktrees) and Git/Ship/Merge are disabled. Use "Init git" in the Git panel to enable them.
                  </TooltipContent>
                </Tooltip>
              )}
              <Tooltip>
                <TooltipTrigger
                  render={
                    <span
                      role="button"
                      tabIndex={0}
                      aria-label="Remove workspace"
                      onClick={(e) => { e.stopPropagation(); handleDeleteWorkspace(ws); }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          e.stopPropagation();
                          handleDeleteWorkspace(ws);
                        }
                      }}
                      className="hidden size-4 shrink-0 items-center justify-center rounded text-muted-foreground/70 hover:bg-secondary hover:text-foreground transition-colors group-hover:flex"
                    >
                      <svg
                        width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                        strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"
                      >
                        <path d="M18 6 6 18" /><path d="m6 6 12 12" />
                      </svg>
                    </span>
                  }
                />
                <TooltipContent side="top" className="text-[10px]">Remove workspace</TooltipContent>
              </Tooltip>
            </div>

            {isExpanded && (
              <>
                {filteredSessions.map((s) => {
                  const shortcutIdx = isShortcutWorkspace ? nonCompletedSessions.indexOf(s) : -1;
                  const shortcutNumber = shortcutIdx >= 0 && shortcutIdx < 9 ? shortcutIdx + 1 : undefined;
                  return (
                  <SessionRow
                    key={s.id}
                    session={s}
                    workspace={ws}
                    isActive={activeSessionId === s.id}
                    shortcutNumber={shortcutNumber}
                    onSelect={() => handleSessionClick(s)}
                    onOpenBeside={() => handleSessionClick(s, "beside")}
                    onMoveToTab={() => moveSessionToTab(s.id)}
                    onRename={(newName) => renameSession(s, newName)}
                    onDelete={() => void deleteSession(s)}
                  />
                  );
                })}

                {addingSessionFor === ws.id ? (
                  <div className="flex items-center gap-1 pl-7 pr-3 py-1">
                    <input
                      type="text"
                      value={newSessionName}
                      onChange={(e) => setNewSessionName(e.target.value.replace(/[^a-zA-Z0-9áéíóúñÁÉÍÓÚÑ\s]/g, ""))}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") handleCreateSession(ws.id);
                        if (e.key === "Escape") { setAddingSessionFor(null); setNewSessionName(""); }
                      }}
                      placeholder="Session name..."
                      className="flex-1 h-5 bg-transparent border-b border-border text-[11px] text-foreground outline-none placeholder:text-muted-foreground/50"
                      autoFocus
                    />
                  </div>
                ) : (
                  <button
                    onClick={() => setAddingSessionFor(ws.id)}
                    className="flex w-full items-center gap-1.5 pl-7 pr-3 py-1 text-left text-muted-foreground/50 hover:text-muted-foreground transition-colors"
                  >
                    <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <path d="M12 5v14" /><path d="M5 12h14" />
                    </svg>
                    <span className="text-[10px]">New session</span>
                  </button>
                )}
              </>
            )}
          </div>
        );
        });
        return (
          <>
            {rows}
            {/* Drop-slot indicator after the last row (visual only). */}
            <div
              className={`mx-3 h-0.5 rounded-full transition-colors ${reorderMode && dropTargetIdx === workspaces.length ? "bg-primary" : "bg-transparent"}`}
            />
          </>
        );
      })()}

      {workspaces.length === 0 && (
        <div className="flex items-center justify-center py-8">
          <span className="text-[11px] text-muted-foreground">No workspaces</span>
        </div>
      )}

      {/* MergeModal is now hosted in GitPanel (single entry point). The
          leader m shortcut still triggers it via triggerMergeAtom which
          GitPanel listens to. */}
      <ProjectPickerModal
        open={projectPickerOpen}
        onOpenChange={setProjectPickerOpen}
        workspaces={workspaces}
        preselectedId={activeSession?.workspace_id ?? null}
        onPick={(wsId) => {
          setExpandedIds((prev) => { const next = new Set(prev); next.add(wsId); return next; });
          setAddingSessionFor(wsId);
          // Dialog unmount steals focus — re-focus the new-session input after the next paint.
          setTimeout(() => {
            const input = document.querySelector(`input[placeholder="Session name..."]`) as HTMLInputElement | null;
            input?.focus();
          }, 50);
        }}
      />
      {agentPicker && (
        <AgentPickerModal
          open={true}
          onOpenChange={(o) => { if (!o) setAgentPicker(null); }}
          agents={agentPicker.agents}
          sessionName={agentPicker.sessionName}
          workspaceId={agentPicker.workspaceId}
          repoPath={workspaces.find((w) => w.id === agentPicker.workspaceId)?.repo_path ?? null}
          preselectedId={agentPicker.defaultId}
          onPick={(agentId, launchOptions, envShells, placement) => {
            const { workspaceId, sessionName } = agentPicker;
            setAgentPicker(null);
            void spawnSession(workspaceId, sessionName, agentId, launchOptions, envShells, placement);
          }}
        />
      )}
    </div>
  );
}
