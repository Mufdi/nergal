import { useState, useEffect, useLayoutEffect, useRef, useCallback } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { configAtom } from "@/stores/config";
import { useFocusPulse } from "@/hooks/useFocusPulse";
import { confirm as swalConfirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { renameCommandFor } from "@/lib/renameCommand";
import { Pencil, Pin, Trash2 } from "lucide-react";
import { TextInputDialog } from "@/components/ui/TextInputDialog";
import {
  confirmAndDeleteSession,
  deleteSessionWithGraceAction,
  deleteWorkspaceWithGraceAction,
} from "@/stores/pendingDeletes";
import { workspaceDefaultPinsMapAtom } from "@/stores/pinnedNotes";
import { moveSessionToTabAction } from "@/stores/sessionPlacement";
import { openPlacement, SIDEBAR_SELECTED_SESSION_SELECTOR } from "@/lib/sessionOpenIntent";
import { focusZoneAtom, previousNonTerminalZoneAtom, triggerMergeAtom, focusedWorkspaceIdAtom, sidebarKeyboardEntryAtom } from "@/stores/shortcuts";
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
  sessionNameMapAtom,
  activeSessionIdAtom,
  selectedWorkspaceIdAtom,
  type Workspace,
  type Session,
} from "@/stores/workspace";
import { appStore } from "@/stores/jotaiStore";
import { toastsAtom } from "@/stores/toast";
import { buildCollapsedLayout, currentIndex, moveCursor } from "@/lib/collapsedSidebar";
import { useOpenSession, useSidebarController, type SidebarController } from "@/components/layout/useSidebarController";
import { SessionRow } from "@/components/session/SessionRow";
import { SessionIndicator } from "@/components/session/SessionIndicator";
import { ProjectPickerModal } from "@/components/session/ProjectPickerModal";
import { AgentPickerModal } from "@/components/session/AgentPickerModal";
import { PickerDialog } from "@/components/ui/PickerDialog";
import {
  SIDEBAR_SELECTED_SESSION_SELECTOR as SELECTED_ROW_IN_SIDEBAR,
  clearChatsPlan,
  isClearChatsKey,
  type ClearChatsOption,
} from "@/lib/sidebarConversations";
import { crossSessionConversationsAtom } from "@/stores/crossSession";
import { sessionColorMapAtom, NEUTRAL_SESSION_COLOR } from "@/stores/sessionColors";
import { leaderPendingAtom } from "@/stores/leader";
import { invoke } from "@/lib/tauri";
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
  const focusZone = useAtomValue(focusZoneAtom);
  const isActive = focusZone === "sidebar";
  const config = useAtomValue(configAtom);
  const sessionColors = useAtomValue(sessionColorMapAtom);
  const isPulsing = useFocusPulse(isActive);
  const showAccent = config.panel_focus_pulse ? isPulsing : isActive;
  const borderClass = showAccent ? "border-primary" : "border-border";
  const dotGridClass = config.sidebar_dot_grid ? "nergal-dot-grid" : "";
  const controller = useSidebarController(collapsed);
  const { workspaces, activeSession } = controller;

  const [clearChats, setClearChats] = useState<{ sessionId: string; options: ClearChatsOption[] } | null>(null);
  const [clearOpen, setClearOpen] = useState(false);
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

  useEffect(() => {
    function onClearChats(e: KeyboardEvent) {
      const target = e.target as HTMLElement | null;
      const selected = document.querySelector<HTMLElement>(SELECTED_ROW_IN_SIDEBAR);
      const sessionId = selected?.dataset.sessionId ?? null;
      const allowed = isClearChatsKey(
        {
          code: e.code,
          key: e.key,
          ctrlKey: e.ctrlKey,
          altKey: e.altKey,
          metaKey: e.metaKey,
          shiftKey: e.shiftKey,
          repeat: e.repeat,
          defaultPrevented: e.defaultPrevented,
          targetIsField:
            !!target &&
            (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable),
        },
        {
          focusZone: appStore.get(focusZoneAtom),
          leaderPending: appStore.get(leaderPendingAtom) !== null,
          dialogOpen: document.querySelector('[data-slot="dialog-content"]') !== null,
          selectedSessionId: sessionId,
          targetInMenu: target?.closest('[role="menu"]') != null,
        },
      );
      if (!allowed || !sessionId) return;
      e.preventDefault();
      e.stopPropagation();
      void runClearChats(sessionId);
    }
    window.addEventListener("keydown", onClearChats, true);
    return () => window.removeEventListener("keydown", onClearChats, true);
  }, []);

  function focusSessionRow(sessionId: string) {
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(`[data-session-id="${CSS.escape(sessionId)}"]`)?.focus(),
    );
  }

  async function deleteConversations(chosen: ClearChatsOption["conversations"]) {
    try {
      await invoke("cross_session_clear_conversations", {
        conversations: chosen.map((c) => c.participants),
      });
    } catch (err) {
      appStore.set(toastsAtom, { type: "error", message: "Could not clear chats", description: String(err) });
    }
  }

  async function runClearChats(sessionId: string) {
    const names = appStore.get(sessionNameMapAtom);
    const nameOf = (id: string) => names.get(id) ?? id.slice(0, 8);
    const plan = clearChatsPlan(
      sessionId,
      appStore.get(crossSessionConversationsAtom),
      nameOf,
      (c) => c.pending_delivery === true,
    );
    if (plan.kind === "none") {
      appStore.set(toastsAtom, { type: "info", message: plan.toast });
      return;
    }
    if (plan.kind === "choose") {
      setClearChats({ sessionId, options: plan.options });
      setClearOpen(true);
      return;
    }
    const ok = await swalConfirm({
      title: "Delete conversation?",
      body: plan.html,
      confirmLabel: "Delete",
      destructive: true,
    });
    if (!ok) {
      focusSessionRow(sessionId);
      return;
    }
    await deleteConversations([plan.conversation]);
    focusSessionRow(sessionId);
  }

  function updateSidebarSelection(container: HTMLElement, idx: number) {
    const items = Array.from(container.querySelectorAll<HTMLElement>("[data-nav-item]"));
    for (const item of items) item.removeAttribute("data-nav-selected");
    if (items[idx]) {
      items[idx].setAttribute("data-nav-selected", "true");
      items[idx].scrollIntoView({ block: "nearest" });
    }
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

    const idx = currentIndex(items.map((item) => item.dataset.navSelected === "true"));
    const selectedItem = idx >= 0 ? items[idx] : null;

    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      updateSidebarSelection(container, moveCursor(idx, items.length, e.key));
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
      <PickerDialog
        open={clearOpen}
        onOpenChange={(open) => {
          setClearOpen(open);
          if (!open && clearChats) focusSessionRow(clearChats.sessionId);
        }}
        title="Clear chats"
        description="Pick a conversation to delete"
        ariaLabel="Conversations to delete"
        confirmLabel="delete"
        options={(clearChats?.options ?? []).map((option) => ({
          ...option,
          separated: option.destructive,
          dots: option.destructive
            ? undefined
            : option.conversations[0].participants
                .filter((p) => p !== clearChats?.sessionId)
                .map((p) => (sessionColors[p] ?? NEUTRAL_SESSION_COLOR).dot),
        }))}
        onPick={(option) => {
          void deleteConversations(option.conversations);
        }}
      />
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
              <WorkspacesView controller={controller} />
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

      <ProjectPickerModal
        open={controller.projectPickerOpen}
        onOpenChange={controller.setProjectPickerOpen}
        workspaces={workspaces}
        preselectedId={activeSession?.workspace_id ?? null}
        onPick={(wsId) => {
          controller.revealNewSessionInput(wsId);
          // Dialog unmount steals focus — re-focus the new-session input after the next paint.
          setTimeout(() => {
            const input = document.querySelector(`input[placeholder="Session name..."]`) as HTMLInputElement | null;
            input?.focus();
          }, 50);
        }}
      />
      {controller.agentPicker && (
        <AgentPickerModal
          open={true}
          onOpenChange={(o) => { if (!o) controller.setAgentPicker(null); }}
          agents={controller.agentPicker.agents}
          sessionName={controller.agentPicker.sessionName}
          workspaceId={controller.agentPicker.workspaceId}
          repoPath={workspaces.find((w) => w.id === controller.agentPicker?.workspaceId)?.repo_path ?? null}
          preselectedId={controller.agentPicker.defaultId}
          onPick={(agentId, launchOptions, envShells, placement, picks) => {
            const picker = controller.agentPicker;
            if (!picker) return;
            controller.setAgentPicker(null);
            void controller.spawnSession(picker.workspaceId, picker.sessionName, agentId, launchOptions, envShells, placement, picks);
          }}
        />
      )}
    </div>
  );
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
  const focusZone = useAtomValue(focusZoneAtom);
  const isActive = focusZone === "sidebar";
  const config = useAtomValue(configAtom);
  const isPulsing = useFocusPulse(isActive);
  const showAccent = config.panel_focus_pulse ? isPulsing : isActive;
  const borderClass = showAccent ? "border-primary" : "border-border";
  const dotGridClass = config.sidebar_dot_grid ? "nergal-dot-grid" : "";
  const { renameSession, deleteSession } = useSessionActions();
  const openFromSidebar = useOpenSession();
  const [renameTarget, setRenameTarget] = useState<Session | null>(null);

  const layout = buildCollapsedLayout(workspaces);

  return (
    <TooltipProvider delay={0}>
    <div className={`flex h-full w-full flex-col items-center gap-0.5 rounded-lg border-2 ${borderClass} bg-card ${dotGridClass} py-1 nergal-panel-focus`}>
      <div className="mb-2 mt-1 flex shrink-0 items-center justify-center px-1.5">
        <NergalN size={20} />
      </div>
      {layout.map((entry) => {
        if (entry.kind === "separator") {
          return (
            <Tooltip key={`sep-${entry.workspaceId}`}>
              <TooltipTrigger
                render={
                  <div role="separator" className="flex h-2 w-full shrink-0 items-center px-1" />
                }
              >
                <div className="h-px w-full bg-border" />
              </TooltipTrigger>
              <TooltipContent side="right" sideOffset={4}>
                <span className="text-[11px] font-medium">{entry.workspaceName}</span>
              </TooltipContent>
            </Tooltip>
          );
        }
        const { session: s, workspace } = entry;
        return (
        <Tooltip key={s.id}>
          <TooltipTrigger
            render={<div role="button" tabIndex={-1} />}
            data-nav-item
            data-collapsed-icon
            data-session-id={s.id}
            data-icon-workspace-id={workspace.id}
            data-cursor-label={`${workspace.name} · ${s.name}`}
            onClick={(e: React.MouseEvent) => openFromSidebar(s, openPlacement(e))}
            className={`relative flex size-4 cursor-pointer items-center justify-center rounded transition-colors ${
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
        );
      })}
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

function WorkspacesView({ controller }: { controller: SidebarController }) {
  const {
    workspaces,
    expandedIds,
    setExpandedIds,
    addingSessionFor,
    setAddingSessionFor,
    newSessionName,
    setNewSessionName,
    handleAddWorkspace,
    handleCreateSession,
  } = controller;
  const { renameSession, deleteSession } = useSessionActions();
  const openFromSidebar = useOpenSession();
  const deleteWorkspaceWithGrace = useSetAtom(deleteWorkspaceWithGraceAction);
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
  const moveSessionToTab = useSetAtom(moveSessionToTabAction);
  const triggerMergeSignal = useAtomValue(triggerMergeAtom);
  const focusedWorkspaceId = useAtomValue(focusedWorkspaceIdAtom);
  const workspaceDefaultPins = useAtomValue(workspaceDefaultPinsMapAtom);
  const setSelectedWorkspaceId = useSetAtom(selectedWorkspaceIdAtom);
  const focusZone = useAtomValue(focusZoneAtom);

  // Merge entry point moved to GitPanel — it owns both the visible button
  // and the leader m shortcut handler.
  void triggerMergeSignal;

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
                    onSelect={() => openFromSidebar(s)}
                    onOpenBeside={() => openFromSidebar(s, "beside")}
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
    </div>
  );
}
