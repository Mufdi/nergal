import { useState, useEffect, useRef, useCallback, type ComponentType, type ReactNode } from "react";
import { useAtomValue, useSetAtom, useAtom } from "jotai";
import {
  activeSessionIdAtom,
  activeWorkspaceAtom,
  paneLayoutAtom,
  workspacesAtom,
  sessionTabIdsAtom,
} from "@/stores/workspace";
import {
  activeTabAtom,
  activeTabsAtom,
  activeTabIdAtom,
  activePanelViewAtom,
  expandRightPanelAtom,
  currentSpecArtifactAtom,
  type TabType,
} from "@/stores/rightPanel";
import { toggleRightPanelAtom, focusZoneAtom, toggleQuake, openShellPane } from "@/stores/shortcuts";
import { visiblePanelButtonTypes } from "./topBarPanels";
import { quakeOpenMapAtom } from "@/stores/quake";
import { softCloseSessionAction } from "@/stores/sessionTabs";
import { moveSessionToTabAction, openSessionAction } from "@/stores/sessionPlacement";
import { openPlacement } from "@/lib/sessionOpenIntent";
import { measurePaneCapacity } from "@/components/terminal/paneRoom";
import * as terminalService from "@/components/terminal/terminalService";
import { ContextMenuRoot, ContextMenuTrigger } from "@/components/ui/dropdown-menu";
import { SessionMenu, useSessionMenu } from "@/components/session/SessionMenu";
import type { Session } from "@/stores/workspace";
import { triggerShipAtom } from "@/stores/ship";
import { activeGitInfoAtom, refreshGitInfoAtom, conflictedFilesMapAtom, refreshConflictedFilesAtom, activeConflictedFilesAtom } from "@/stores/git";
import { selectedConflictFileMapAtom } from "@/stores/conflict";
import { gitChipModeAtom } from "@/stores/git";
import { pendingAsksAtom, pendingAttentionAtom } from "@/stores/askUser";
import { programStatusMapAtom } from "@/stores/programStatus";
import { isAwaitingSession } from "@/lib/sessionIndicatorState";
import { paneTabMarker, type PaneTabMarker } from "@/lib/paneLayout";
import {
  pinnedNotesMapAtom,
  injectionTierMapAtom,
  type ContextInjectionTier,
} from "@/stores/pinnedNotes";
import { obsidianEnabledAtom } from "@/stores/obsidian";
import {
  clickupBindingMapAtom,
  clickupConfiguredAtom,
  clickupDetailTaskIdAtom,
  clickupPinsMapAtom,
  clickupTasksAtom,
  resolveActiveClickUpTask,
} from "@/stores/clickup";
import {
  linearBindingMapAtom,
  linearConfiguredAtom,
  linearDetailIssueIdAtom,
  linearIssuesAtom,
  linearPinsMapAtom,
  resolveActiveLinearIssue,
} from "@/stores/linear";
import { toastsAtom } from "@/stores/toast";
import { configAtom } from "@/stores/config";
import { activePlanCapabilityAtom, fetchPlanCapabilityAction } from "@/stores/plan";
import { appStore } from "@/stores/jotaiStore";
import { invoke } from "@/lib/tauri";
import {
  FileText,
  Files,
  GitCompareArrows,
  ClipboardList,
  GitBranch,
  MessagesSquare,
  Globe,
  ChevronDown,
  ExternalLink,
  ChevronDown as MinimizeIcon,
  Maximize2,
  Minimize2,
  X,
  Upload,
  Rocket,
  AlertTriangle,
  Pin,
  SquareTerminal,
  SquareSplitHorizontal,
  Bot,
} from "lucide-react";
import { ObsidianIcon } from "@/components/icons/ObsidianIcon";
import { ClickUpIcon } from "@/components/icons/ClickUpIcon";
import { LinearIcon } from "@/components/icons/LinearIcon";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Tooltip,
  TooltipProvider,
  TooltipTrigger,
  TooltipContent,
} from "@/components/ui/tooltip";
import { PulseDots } from "@/components/ui/PulseDots";
import { SessionIndicator } from "@/components/session/SessionIndicator";

// Editor logos
import zedLogo from "@/assets/editors/zed.svg";
import vscodeLogo from "@/assets/editors/vscode.svg";
import cursorLogo from "@/assets/editors/cursor.svg";
import webstormLogo from "@/assets/editors/webstorm.svg";
import phpstormLogo from "@/assets/editors/phpstorm.svg";
import pycharmLogo from "@/assets/editors/pycharm.svg";
import neovimLogo from "@/assets/editors/neovim.svg";
import vimLogo from "@/assets/editors/vim.svg";
import sublimeLogo from "@/assets/editors/sublime.png";
import windsurfLogo from "@/assets/editors/windsurf.svg";
import antigravityLogo from "@/assets/editors/antigravity.png";

const EDITOR_LOGO_MAP: Record<string, string> = {
  zed: zedLogo,
  code: vscodeLogo,
  cursor: cursorLogo,
  webstorm: webstormLogo,
  phpstorm: phpstormLogo,
  pycharm: pycharmLogo,
  nvim: neovimLogo,
  vim: vimLogo,
  subl: sublimeLogo,
  windsurf: windsurfLogo,
  antigravity: antigravityLogo,
};

interface TopBarProps {
  onOpenSettings: () => void;
  rightPanelVisible?: boolean;
}

interface EditorInfo {
  id: string;
  name: string;
  command: string;
  available: boolean;
}

function EditorIcon({ editorId, size = 14 }: { editorId: string; size?: number }) {
  const logo = EDITOR_LOGO_MAP[editorId];
  if (logo) {
    return <img src={logo} alt="" width={size} height={size} className="shrink-0" />;
  }
  return <ExternalLink size={size} className="shrink-0" />;
}

function TabMenuShell({
  session,
  onOpenBeside,
  onMoveToTab,
  onCloseTab,
  onClosed,
  children,
}: {
  session: Session;
  onOpenBeside: () => void;
  onMoveToTab: () => void;
  onCloseTab: () => void;
  onClosed: () => void;
  children: ReactNode;
}) {
  const menu = useSessionMenu({
    session,
    surface: "topbar",
    canDelete: false,
    onOpenBeside,
    onMoveToTab,
    onCloseTab,
    onClosed,
  });
  return (
    <ContextMenuRoot {...menu.rootProps}>
      {children}
      <SessionMenu menu={menu} />
    </ContextMenuRoot>
  );
}

/// Honest per-session tooltip for the pinned-notes chip. The tier governs
/// whether (and how) the pins actually reach the agent, so a non-CC session
/// never silently implies its pins are injected.
function pinnedChipTooltip(
  count: number,
  tier: ContextInjectionTier | undefined,
  agentId: string | undefined,
): string {
  const noun = count === 1 ? "pinned note" : "pinned notes";
  switch (tier) {
    case "prompt_preamble":
      return `${count} ${noun} · injected as the first message`;
    case "unsupported":
      return `${count} ${noun} · injection unsupported for ${agentId ?? "this agent"}`;
    default:
      return `${count} ${noun}`;
  }
}

/// Same honesty rule for the active ClickUp task chip: the binding rides the
/// identical injection channel as pinned notes, so an Unsupported-tier agent
/// must not imply the task context reaches it (spec: "the session UI SHALL
/// indicate injection is unsupported"). Wording mirrors pinnedChipTooltip.
function clickupChipTooltip(
  taskName: string,
  tier: ContextInjectionTier | undefined,
  agentId: string | undefined,
): string {
  const unsupported =
    tier === "unsupported" ? ` · injection unsupported for ${agentId ?? "this agent"}` : "";
  return `Active ClickUp task: ${taskName}${unsupported} — click to open it in the panel`;
}

function linearChipTooltip(
  issueName: string,
  tier: ContextInjectionTier | undefined,
  agentId: string | undefined,
): string {
  const unsupported =
    tier === "unsupported" ? ` · injection unsupported for ${agentId ?? "this agent"}` : "";
  return `Active Linear issue: ${issueName}${unsupported} — click to open its detail`;
}

function linearPinsChipTooltip(
  count: number,
  tier: ContextInjectionTier | undefined,
  agentId: string | undefined,
): string {
  const noun = count === 1 ? "Linear issue pinned as context" : "Linear issues pinned as context";
  const unsupported =
    tier === "unsupported" ? ` · injection unsupported for ${agentId ?? "this agent"}` : "";
  return `${count} ${noun}${unsupported}`;
}

/// Pinned ClickUp tasks ride the same injection channel as pinned notes —
/// same tier honesty as pinnedChipTooltip.
function clickupPinsChipTooltip(
  count: number,
  tier: ContextInjectionTier | undefined,
  agentId: string | undefined,
): string {
  const noun = count === 1 ? "ClickUp task pinned as context" : "ClickUp tasks pinned as context";
  const unsupported =
    tier === "unsupported" ? ` · injection unsupported for ${agentId ?? "this agent"}` : "";
  return `${count} ${noun}${unsupported}`;
}

const PANEL_BUTTONS: {
  type: TabType;
  label: string;
  shortcut: string;
  icon: ComponentType<{ size?: number | string; className?: string }>;
}[] = [
  { type: "plan", label: "Plan", shortcut: "Ctrl+Shift+P", icon: FileText },
  { type: "file", label: "Files", shortcut: "Ctrl+Space Shift+F", icon: Files },
  { type: "diff", label: "Diff", shortcut: "Ctrl+Shift+D", icon: GitCompareArrows },
  { type: "spec", label: "Spec", shortcut: "Ctrl+Shift+S", icon: ClipboardList },
  { type: "git", label: "Git", shortcut: "Ctrl+Shift+G", icon: GitBranch },
  { type: "browser", label: "Browser", shortcut: "Ctrl+Space B", icon: Globe },
  { type: "obsidiannote", label: "Obsidian", shortcut: "Ctrl+Shift+O", icon: ObsidianIcon },
  { type: "clickup", label: "ClickUp", shortcut: "Ctrl+Space C", icon: ClickUpIcon },
  { type: "linear", label: "Linear", shortcut: "Ctrl+Space L", icon: LinearIcon },
  { type: "crosssession", label: "Cross-session", shortcut: "Ctrl+Space X", icon: MessagesSquare },
  { type: "agentactivity", label: "Agent activity", shortcut: "Ctrl+Space Shift+A", icon: Bot },
];


const PANE_MARKER_CLASS: Record<PaneTabMarker | "none", string> = {
  focused: "shadow-[inset_0_-3px_0_0_var(--color-primary)]",
  other: "shadow-[inset_0_-1px_0_0_var(--color-muted-foreground)]",
  none: "",
};

export function TopBar({ onOpenSettings, rightPanelVisible = true }: TopBarProps) {
  const sessionId = useAtomValue(activeSessionIdAtom);
  const paneLayout = useAtomValue(paneLayoutAtom);
  const workspace = useAtomValue(activeWorkspaceAtom);
  const activeWorkspaceIsGit = workspace?.is_git ?? true;
  const workspaces = useAtomValue(workspacesAtom);
  const activeTab = useAtomValue(activeTabAtom);
  const tabs = useAtomValue(activeTabsAtom);
  const activePanelView = useAtomValue(activePanelViewAtom);
  const config = useAtomValue(configAtom);
  const planCapability = useAtomValue(activePlanCapabilityAtom);
  const fetchPlanCapability = useSetAtom(fetchPlanCapabilityAction);

  useEffect(() => {
    if (sessionId) fetchPlanCapability(sessionId);
  }, [sessionId, fetchPlanCapability]);

  const planAvailable = planCapability?.kind !== "NotApplicable";
  const obsidianEnabled = useAtomValue(obsidianEnabledAtom);
  const clickupConfigured = useAtomValue(clickupConfiguredAtom);
  const linearConfigured = useAtomValue(linearConfiguredAtom);
  const clickupBindingMap = useAtomValue(clickupBindingMapAtom);
  const linearBindingMap = useAtomValue(linearBindingMapAtom);
  const linearPinsMap = useAtomValue(linearPinsMapAtom);
  const linearIssues = useAtomValue(linearIssuesAtom);
  const clickupPinsMap = useAtomValue(clickupPinsMapAtom);
  const clickupTasks = useAtomValue(clickupTasksAtom);
  const visibleTypes = visiblePanelButtonTypes({
    planAvailable,
    obsidianEnabled,
    clickupConfigured,
    linearConfigured,
    crossSessionEnabled: config.cross_session?.enabled === true,
    agentControlEnabled: config.agent_control?.enabled === true,
  });
  const visiblePanelButtons = PANEL_BUTTONS.filter((b) => visibleTypes.includes(b.type));

  const setActiveSessionId = useSetAtom(activeSessionIdAtom);
  const [sessionTabIds, setSessionTabIds] = useAtom(sessionTabIdsAtom);
  const softCloseSession = useSetAtom(softCloseSessionAction);
  const openSession = useSetAtom(openSessionAction);
  const moveSessionToTab = useSetAtom(moveSessionToTabAction);
  const setActiveTabId = useSetAtom(activeTabIdAtom);
  const setActivePanelView = useSetAtom(activePanelViewAtom);
  const setExpand = useSetAtom(expandRightPanelAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const setToggleRight = useSetAtom(toggleRightPanelAtom);
  const setTriggerShip = useSetAtom(triggerShipAtom);
  const refreshGit = useSetAtom(refreshGitInfoAtom);
  const refreshConflicts = useSetAtom(refreshConflictedFilesAtom);
  const activeGitInfo = useAtomValue(activeGitInfoAtom);
  const conflictedFilesMap = useAtomValue(conflictedFilesMapAtom);
  const pinnedNotesMap = useAtomValue(pinnedNotesMapAtom);
  const injectionTierMap = useAtomValue(injectionTierMapAtom);
  const activeConflictedFiles = useAtomValue(activeConflictedFilesAtom);
  const setSelectedConflictMap = useSetAtom(selectedConflictFileMapAtom);
  const setChipModeMap = useSetAtom(gitChipModeAtom);
  const quakeOpenMap = useAtomValue(quakeOpenMapAtom);
  const quakeOpen = sessionId ? (quakeOpenMap[sessionId] ?? false) : false;
  const pendingAsks = useAtomValue(pendingAsksAtom);
  const pendingAttention = useAtomValue(pendingAttentionAtom);
  const programStatus = useAtomValue(programStatusMapAtom);
  const addToast = useSetAtom(toastsAtom);
  const activeSession = workspace?.sessions.find((s) => s.id === sessionId) ?? null;
  const isWorktreeSession = activeSession?.worktree_path != null;

  const [editors, setEditors] = useState<EditorInfo[]>([]);
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const [isMaximized, setIsMaximized] = useState(false);
  const [pushBusy, setPushBusy] = useState(false);
  const tabsContainerRef = useRef<HTMLDivElement>(null);
  const dragIdRef = useRef<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);
  const dropSideRef = useRef<"left" | "right">("left");

  useEffect(() => {
    if (!sessionId) return;
    setSessionTabIds((prev) => {
      if (prev.includes(sessionId)) return prev;
      return [...prev, sessionId];
    });
  }, [sessionId, setSessionTabIds]);

  // Periodically refresh conflicts for all session tabs so the badge stays accurate.
  useEffect(() => {
    for (const id of sessionTabIds) refreshConflicts(id);
    const t = setInterval(() => {
      for (const id of sessionTabIds) refreshConflicts(id);
    }, 15000);
    return () => clearInterval(t);
  }, [sessionTabIds, refreshConflicts]);

  useEffect(() => {
    invoke<EditorInfo[]>("detect_editors").then(setEditors).catch(() => {});
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized).catch(() => {});
    const unlisten = win.onResized(() => {
      win.isMaximized().then(setIsMaximized).catch(() => {});
    });
    return () => { unlisten.then((fn) => fn()); };
  }, []);

  const available = editors.filter((e) => e.available);
  const preferred = config.preferred_editor
    ? available.find((e) => e.id === config.preferred_editor)
    : available[0];

  const workspaceName = workspace?.name ?? "nergal";

  const sessionMap = new Map<string, { session: import("@/stores/workspace").Session; workspaceName: string }>();
  for (const ws of workspaces) {
    for (const s of ws.sessions) {
      sessionMap.set(s.id, { session: s, workspaceName: ws.name });
    }
  }

  function handleOpenPanel(type: TabType) {
    if (activeTab?.type === type && rightPanelVisible) {
      setToggleRight((n) => n + 1);
      return;
    }
    if (activePanelView === type && !activeTab && rightPanelVisible) {
      setToggleRight((n) => n + 1);
      return;
    }

    const lastOfType = [...tabs].reverse().find((t) => t.type === type);
    if (lastOfType) {
      setActiveTabId(lastOfType.id);
    } else {
      setActiveTabId(null);
    }
    setActivePanelView(type);
    setFocusZone("panel");
    setExpand((n) => n + 1);
  }

  function openEditor(editorId: string) {
    if (!sessionId) return;
    const tab = appStore.get(activeTabAtom);

    let filePath: string | null = null;
    let specChangeName: string | null = null;
    let specArtifactPath: string | null = null;

    if (tab?.data) {
      if (tab.type === "diff" || tab.type === "file" || tab.type === "plan") {
        filePath = (tab.data.path as string) ?? null;
      } else if (tab.type === "spec") {
        const specCtx = appStore.get(currentSpecArtifactAtom);
        if (specCtx) {
          specChangeName = specCtx.changeName;
          specArtifactPath = specCtx.artifactPath;
        }
      }
    }

    invoke("open_in_editor", { sessionId, editorId, filePath, specChangeName, specArtifactPath }).catch(() => {});
    setDropdownOpen(false);
  }

  function handleSelectTab(id: string) {
    setActiveSessionId(id);
  }

  function focusTerminalAfterMenu() {
    setFocusZone("terminal");
    requestAnimationFrame(() => terminalService.focusActive());
  }

  function openBeside(id: string) {
    return openSession({ sessionId: id, placement: "beside", capacity: measurePaneCapacity() });
  }

  function handleOpenBeside(id: string) {
    if (openBeside(id) !== "no-room") focusTerminalAfterMenu();
  }

  /// Active-task chip click: open only the floating detail (mounted at the
  /// Workspace layer) — never drag the right panel along with it.
  function handleFocusClickUpTask(taskId: string) {
    appStore.set(clickupDetailTaskIdAtom, taskId);
  }

  /// Active-issue chip click: open the floating Linear detail (mounted at the
  /// Workspace layer), mirroring handleFocusClickUpTask.
  function handleFocusLinearIssue(issueId: string) {
    appStore.set(linearDetailIssueIdAtom, issueId);
  }

  function handleCloseTab(id: string, e: React.MouseEvent) {
    e.stopPropagation();
    // Soft-close: tab disappears immediately but the PTY keeps running for
    // SOFT_CLOSE_TTL_MS so the toast's Undo (or Ctrl+Shift+T) can restore
    // the session without re-spawning Claude. Owns its own active-session
    // bookkeeping so we don't double-flip here.
    softCloseSession(id);
  }

  function handleMiddleClick(id: string, e: React.MouseEvent) {
    if (e.button === 1) handleCloseTab(id, e);
  }

  const handleDragStart = useCallback((id: string, e: React.DragEvent) => {
    dragIdRef.current = id;
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", id);
    (e.currentTarget as HTMLElement).style.opacity = "0.5";
  }, []);

  const handleDragEnd = useCallback((e: React.DragEvent) => {
    dragIdRef.current = null;
    setDragOverId(null);
    (e.currentTarget as HTMLElement).style.opacity = "1";
  }, []);

  const handleDragOver = useCallback((id: string, e: React.DragEvent) => {
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    if (dragIdRef.current && dragIdRef.current !== id) {
      const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
      const midX = rect.left + rect.width / 2;
      dropSideRef.current = e.clientX < midX ? "left" : "right";
      setDragOverId(id);
    }
  }, []);

  const handleDrop = useCallback((targetId: string, e: React.DragEvent) => {
    e.preventDefault();
    const sourceId = dragIdRef.current;
    if (!sourceId || sourceId === targetId) return;
    setSessionTabIds((prev) => {
      const next = prev.filter((id) => id !== sourceId);
      const targetIdx = next.indexOf(targetId);
      const insertIdx = dropSideRef.current === "right" ? targetIdx + 1 : targetIdx;
      next.splice(insertIdx, 0, sourceId);
      return next;
    });
    setDragOverId(null);
    dragIdRef.current = null;
  }, [setSessionTabIds]);

  return (
    <TooltipProvider delay={0}>
    <div className="flex h-8 shrink-0 items-center bg-card px-2">
      {/* Left: settings + workspace */}
      <div className="flex items-center gap-1.5 shrink-0">
        <button
          onClick={onOpenSettings}
          className="flex size-7 items-center justify-center rounded text-muted-foreground hover:bg-accent/20 hover:text-foreground transition-colors"
          aria-label="Settings"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
            <circle cx="12" cy="12" r="3" />
          </svg>
        </button>
        <span className="text-[11px] font-medium text-muted-foreground truncate max-w-28">
          {workspaceName}
        </span>
      </div>

      {/* Separator */}
      <div className="mx-2 h-4 w-px bg-border/40" />

      {/* Session tabs */}
      <div
        ref={tabsContainerRef}
        className="flex flex-1 items-center gap-0.5 overflow-x-auto scrollbar-none"
        data-tauri-drag-region
      >
        {sessionTabIds.map((tabId) => {
          const entry = sessionMap.get(tabId);
          if (!entry) return null;
          const isActive = tabId === sessionId;
          const paneMarker = paneTabMarker(tabId, paneLayout);
          const isAwaiting = isAwaitingSession({
            pendingAsk: !!pendingAsks[tabId],
            pendingAttention: !!pendingAttention[tabId],
            root: programStatus[tabId],
          });
          const tabButton = (
            <button
              draggable
              aria-current={paneMarker === "focused" ? "true" : undefined}
              onClick={(e) => {
                if (!e.currentTarget.contains(e.target as Node)) return;
                if (openPlacement(e) === "beside") handleOpenBeside(tabId);
                else handleSelectTab(tabId);
              }}
              onMouseDown={(e) => handleMiddleClick(tabId, e)}
              onDragStart={(e) => handleDragStart(tabId, e)}
              onDragEnd={handleDragEnd}
              onDragOver={(e) => handleDragOver(tabId, e)}
              onDrop={(e) => handleDrop(tabId, e)}
              className={`group relative flex h-6 max-w-44 items-center gap-1.5 rounded px-2 text-[11px] transition-all ${
                isActive
                  ? "bg-secondary text-foreground"
                  : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground/80"
              } ${dragOverId === tabId && dropSideRef.current === "left" ? "border-l-2 border-l-primary/60" : ""} ${dragOverId === tabId && dropSideRef.current === "right" ? "border-r-2 border-r-primary/60" : ""} ${isAwaiting ? "nergal-ask-pending" : ""} ${PANE_MARKER_CLASS[paneMarker ?? "none"]}`}
            />
          );
          return (
            <TabMenuShell
              key={tabId}
              session={entry.session}
              onOpenBeside={() => openBeside(tabId)}
              onMoveToTab={() => moveSessionToTab(tabId)}
              onCloseTab={() => softCloseSession(tabId)}
              onClosed={focusTerminalAfterMenu}
            >
            <ContextMenuTrigger render={tabButton}>
              {/* Status indicator */}
              <SessionIndicator sessionId={tabId} sessionStatus={entry.session.status} size="xs" />

              {/* Session name: min width guarantees it never gets crushed to
                  zero by the shrink-0 chips that follow. */}
              <span className="min-w-10 truncate">{entry.session.name}</span>

              {/* Conflict dot */}
              {(conflictedFilesMap[tabId]?.length ?? 0) > 0 && (
                <Tooltip>
                  <TooltipTrigger
                    render={<span className="flex size-1.5 shrink-0 rounded-full bg-red-500 animate-pulse" />}
                  />
                  <TooltipContent side="bottom">{conflictedFilesMap[tabId].length} conflicted file(s)</TooltipContent>
                </Tooltip>
              )}

              {/* Pinned-notes chip — Tooltip (not native title) for the TopBar's
                  instant delay-0 hover, same as the ClickUp/Linear chips. */}
              {(() => {
                const count = (pinnedNotesMap[tabId] ?? entry.session.pinned_note_paths ?? []).length;
                if (count === 0) return null;
                return (
                  <Tooltip>
                    <TooltipTrigger
                      render={<span className="flex shrink-0 items-center gap-0.5 text-[10px] text-muted-foreground/70" />}
                    >
                      <Pin className="size-2.5" />
                      {count}
                    </TooltipTrigger>
                    <TooltipContent side="bottom">
                      {pinnedChipTooltip(count, injectionTierMap[tabId], entry.session.agent_id)}
                    </TooltipContent>
                  </Tooltip>
                );
              })()}

              {/* Pinned ClickUp tasks chip — count only, like the notes chip.
                  Tooltip component (not native title) for the TopBar's
                  instant delay-0 hover. */}
              {(() => {
                const count = (clickupPinsMap[tabId] ?? entry.session.pinned_clickup_task_ids ?? []).length;
                if (count === 0) return null;
                return (
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <span className="flex shrink-0 items-center gap-0.5 text-[10px] text-muted-foreground/70" />
                      }
                    >
                      <ClickUpIcon size={9} className="shrink-0" />
                      {count}
                    </TooltipTrigger>
                    <TooltipContent side="bottom">
                      {clickupPinsChipTooltip(count, injectionTierMap[tabId], entry.session.agent_id)}
                    </TooltipContent>
                  </Tooltip>
                );
              })()}

              {/* Active ClickUp task chip — click focuses it in the panel.
                  min-w-0 (not shrink-0): the chip yields space before the
                  session name does; the full task name lives in the tooltip. */}
              {(() => {
                const boundId = resolveActiveClickUpTask(clickupBindingMap, entry.session);
                if (!boundId) return null;
                const taskName = clickupTasks.find((t) => t.id === boundId)?.name ?? boundId;
                return (
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <span
                          role="button"
                          tabIndex={-1}
                          onClick={(e) => {
                            e.stopPropagation();
                            handleFocusClickUpTask(boundId);
                          }}
                          className="flex min-w-0 max-w-24 items-center gap-1 text-[10px] text-muted-foreground/70 hover:text-foreground transition-colors"
                        />
                      }
                    >
                      <ClickUpIcon size={9} className="shrink-0" />
                      <span className="truncate">{taskName}</span>
                    </TooltipTrigger>
                    <TooltipContent side="bottom">
                      {clickupChipTooltip(taskName, injectionTierMap[tabId], entry.session.agent_id)}
                    </TooltipContent>
                  </Tooltip>
                );
              })()}

              {/* Pinned Linear issues chip — count only, like the ClickUp pins chip. */}
              {(() => {
                const count = (linearPinsMap[tabId] ?? entry.session.pinned_linear_issue_ids ?? []).length;
                if (count === 0) return null;
                return (
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <span className="flex shrink-0 items-center gap-0.5 text-[10px] text-muted-foreground/70" />
                      }
                    >
                      <LinearIcon size={9} className="shrink-0" />
                      {count}
                    </TooltipTrigger>
                    <TooltipContent side="bottom">
                      {linearPinsChipTooltip(count, injectionTierMap[tabId], entry.session.agent_id)}
                    </TooltipContent>
                  </Tooltip>
                );
              })()}

              {/* Active Linear issue chip — click opens its floating detail.
                  Sibling to the ClickUp chip; same min-w-0 yield behavior. */}
              {(() => {
                const boundId = resolveActiveLinearIssue(linearBindingMap, entry.session);
                if (!boundId) return null;
                const issue = linearIssues.find((i) => i.id === boundId);
                const issueName = issue?.identifier ?? issue?.title ?? boundId;
                return (
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <span
                          role="button"
                          tabIndex={-1}
                          onClick={(e) => {
                            e.stopPropagation();
                            handleFocusLinearIssue(boundId);
                          }}
                          className="flex min-w-0 max-w-24 items-center gap-1 text-[10px] text-muted-foreground/70 hover:text-foreground transition-colors"
                        />
                      }
                    >
                      <LinearIcon size={9} className="shrink-0" />
                      <span className="truncate">{issueName}</span>
                    </TooltipTrigger>
                    <TooltipContent side="bottom">
                      {linearChipTooltip(issueName, injectionTierMap[tabId], entry.session.agent_id)}
                    </TooltipContent>
                  </Tooltip>
                );
              })()}

              {/* Close button */}
              <span
                role="button"
                tabIndex={-1}
                onClick={(e) => handleCloseTab(tabId, e)}
                className={`ml-0.5 flex size-4 shrink-0 items-center justify-center rounded-sm transition-colors ${
                  isActive
                    ? "text-muted-foreground/60 hover:text-foreground hover:bg-foreground/10"
                    : "opacity-0 group-hover:opacity-100 text-muted-foreground/40 hover:text-foreground hover:bg-foreground/10"
                }`}
                aria-label="Close tab"
              >
                <X size={10} />
              </span>

              {/* Active tab bottom accent */}
              {isActive && (
                <span className="absolute bottom-0 left-2 right-2 h-px bg-primary/60 rounded-full" />
              )}
            </ContextMenuTrigger>
            </TabMenuShell>
          );
        })}

        {/* Remaining space is draggable */}
        <div className="flex-1 h-full min-w-8" data-tauri-drag-region />
      </div>

      {/* Right: editor button + panel buttons + window controls */}
      <div className="flex items-center gap-0.5 shrink-0">
        {/* Editor: logo + "Open in" + chevron */}
        {preferred && sessionId && (
          <div className="relative flex items-center mr-1.5">
            <button
              onClick={() => openEditor(preferred.id)}
              className="flex h-6 items-center gap-1.5 rounded-l border border-border/40 bg-transparent px-2 text-[11px] text-muted-foreground hover:text-foreground hover:bg-secondary/60 transition-colors"
              aria-label={`Open in ${preferred.name}`}
            >
              <EditorIcon editorId={preferred.id} size={13} />
              <span>Open in</span>
            </button>
            {available.length > 1 ? (
              <button
                onClick={() => setDropdownOpen(!dropdownOpen)}
                className="flex h-6 items-center rounded-r border border-l-0 border-border/40 bg-transparent px-1 text-muted-foreground/40 hover:text-foreground hover:bg-secondary/60 transition-colors"
                aria-label="Choose editor"
              >
                <ChevronDown size={10} />
              </button>
            ) : null}
            {dropdownOpen && (
              <>
                <div className="fixed inset-0 z-40" onClick={() => setDropdownOpen(false)} />
                <div data-nergal-overlay="" className="absolute right-0 top-full z-50 mt-1 w-44 rounded border border-border bg-card py-1 shadow-lg">
                  {available.map((editor) => (
                    <button
                      key={editor.id}
                      onClick={() => openEditor(editor.id)}
                      className={`flex w-full items-center gap-2 px-3 py-1.5 text-[11px] transition-colors ${
                        editor.id === preferred.id
                          ? "text-foreground bg-secondary/50"
                          : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground"
                      }`}
                    >
                      <EditorIcon editorId={editor.id} size={14} />
                      {editor.name}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        )}

        {/* Conflict badge */}
        {sessionId && activeConflictedFiles.length > 0 && (
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  onClick={() => {
                    if (!sessionId) return;
                    const first = activeConflictedFiles[0];
                    setSelectedConflictMap((prev) => ({ ...prev, [sessionId]: first }));
                    setChipModeMap((prev) => ({ ...prev, [sessionId]: "conflicts" }));
                    handleOpenPanel("git");
                  }}
                  className="mr-1 flex h-6 items-center gap-1 rounded bg-red-500/20 px-2 text-[10px] font-medium text-red-300 hover:bg-red-500/30 transition-colors animate-pulse"
                />
              }
            >
              <AlertTriangle size={11} />
              CONFLICT · {activeConflictedFiles.length}
            </TooltipTrigger>
            <TooltipContent>Open Conflicts chip</TooltipContent>
          </Tooltip>
        )}

        {/* Git session actions */}
        {sessionId && activeWorkspaceIsGit && (
          <div className="flex items-center mr-1 gap-0.5 border-r border-border/30 pr-1.5">
            <Tooltip>
              <TooltipTrigger
                render={
                  <div
                    role="button"
                    onClick={async () => {
                      if (pushBusy) return;
                      setPushBusy(true);
                      try {
                        const pushed = await invoke<boolean>("git_push", { sessionId });
                        addToast({
                          message: "Push",
                          description: pushed ? "Pushed to remote" : "Nothing to push",
                          type: pushed ? "success" : "info",
                        });
                        refreshGit(sessionId);
                      } catch (err) {
                        addToast({ message: "Push failed", description: String(err), type: "error" });
                      } finally {
                        setPushBusy(false);
                      }
                    }}
                    className={`flex size-7 items-center justify-center rounded transition-colors cursor-pointer ${
                      activeGitInfo && activeGitInfo.ahead > 0
                        ? "text-foreground hover:bg-secondary/60"
                        : "text-muted-foreground/50 hover:bg-secondary/60 hover:text-foreground"
                    }`}
                    aria-label="Push"
                  />
                }
              >
                {pushBusy ? <PulseDots count={1} dotClassName="size-1.5" /> : <Upload size={14} />}
              </TooltipTrigger>
              <TooltipContent side="bottom">Push (Ctrl+Space P){activeGitInfo && activeGitInfo.ahead > 0 ? ` — +${activeGitInfo.ahead}` : ""}</TooltipContent>
            </Tooltip>

            {isWorktreeSession && (
              <Tooltip>
                <TooltipTrigger
                  render={
                    <div
                      role="button"
                      onClick={() => setTriggerShip({ tick: Date.now(), sessionId, inlineMessage: null })}
                      className="flex size-7 items-center justify-center rounded text-green-500/80 hover:bg-green-500/10 hover:text-green-400 transition-colors cursor-pointer"
                      aria-label="Ship"
                    />
                  }
                >
                  <Rocket size={14} />
                </TooltipTrigger>
                <TooltipContent side="bottom">Ship: commit + push + PR (Ctrl+Shift+Enter)</TooltipContent>
              </Tooltip>
            )}
          </div>
        )}

        {/* Panel buttons */}
        {visiblePanelButtons.map((btn) => {
          const isActive = rightPanelVisible && (activePanelView === btn.type || activeTab?.type === btn.type);
          const Icon = btn.icon;
          return (
            <Tooltip key={btn.type}>
              <TooltipTrigger
                render={
                  <div
                    role="button"
                    onClick={() => handleOpenPanel(btn.type)}
                    className={`flex size-7 items-center justify-center rounded transition-colors cursor-pointer ${
                      isActive
                        ? "text-foreground bg-card"
                        : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                    }`}
                    aria-label={btn.label}
                  />
                }
              >
                <Icon size={14} />
              </TooltipTrigger>
              <TooltipContent side="bottom">
                {btn.label} ({btn.shortcut})
              </TooltipContent>
            </Tooltip>
          );
        })}

        {/* Quake terminal — overlay toggle, not a right-panel view */}
        {sessionId && (
          <Tooltip>
            <TooltipTrigger
              render={
                <div
                  role="button"
                  onClick={() => toggleQuake()}
                  className={`flex size-7 items-center justify-center rounded transition-colors cursor-pointer ${
                    quakeOpen
                      ? "text-foreground bg-card"
                      : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                  }`}
                  aria-label="Quake Terminal"
                />
              }
            >
              <SquareTerminal size={14} />
            </TooltipTrigger>
            <TooltipContent side="bottom">Quake Terminal (Ctrl+&#125;)</TooltipContent>
          </Tooltip>
        )}

        {sessionId && (
          <Tooltip>
            <TooltipTrigger
              render={
                <div
                  role="button"
                  onClick={() => openShellPane()}
                  className="flex size-7 items-center justify-center rounded transition-colors cursor-pointer text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                  aria-label="Shell Pane"
                />
              }
            >
              <SquareSplitHorizontal size={14} />
            </TooltipTrigger>
            <TooltipContent side="bottom">Shell Pane (Alt+&#125;)</TooltipContent>
          </Tooltip>
        )}

        {/* Window controls */}
        <div className="flex items-center ml-1.5 pl-1.5 border-l border-border/30">
          <button
            onClick={() => getCurrentWindow().minimize()}
            className="flex size-7 items-center justify-center rounded text-amber-600 hover:bg-amber-500/15 hover:text-amber-700 dark:text-amber-500/70 dark:hover:text-amber-400 transition-colors"
            aria-label="Minimize"
          >
            <MinimizeIcon size={13} />
          </button>
          <button
            onClick={() => getCurrentWindow().toggleMaximize()}
            className="flex size-7 items-center justify-center rounded text-emerald-600 hover:bg-emerald-500/15 hover:text-emerald-700 dark:text-green-500/70 dark:hover:text-green-400 transition-colors"
            aria-label={isMaximized ? "Restore" : "Maximize"}
          >
            {isMaximized ? <Minimize2 size={13} /> : <Maximize2 size={13} />}
          </button>
          <button
            onClick={() => getCurrentWindow().close()}
            className="flex size-7 items-center justify-center rounded text-red-600 hover:bg-red-500/15 hover:text-red-700 dark:text-red-500/70 dark:hover:text-red-400 transition-colors"
            aria-label="Close"
          >
            <X size={13} />
          </button>
        </div>
      </div>
    </div>
    </TooltipProvider>
  );
}
