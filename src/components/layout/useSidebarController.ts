import { useState, useEffect } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { loadWorkspaceDefaultPinsAtom } from "@/stores/pinnedNotes";
import { addAndPlaceSessionAction, openSessionAction } from "@/stores/sessionPlacement";
import type { SessionPlacement } from "@/lib/sessionOpenIntent";
import { resolveSessionOpen } from "@/lib/collapsedSidebar";
import { measurePaneCapacity } from "@/components/terminal/paneRoom";
import {
  focusZoneAtom,
  triggerResumeSessionAtom,
  triggerNewSessionAtom,
  triggerAddWorkspaceAtom,
  triggerJumpToProjectAtom,
  toggleSidebarAtom,
  focusedWorkspaceIdAtom,
  sidebarKeyboardEntryAtom,
} from "@/stores/shortcuts";
import {
  workspacesAtom,
  workspacesHydratedAtom,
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
import { attachSessionContext, NO_PICKS, type SessionContextPicks } from "@/stores/sessionContext";
import { openTabAction } from "@/stores/rightPanel";
import { appStore } from "@/stores/jotaiStore";
import { consumeCounterSignal, consumeJumpSignal } from "@/stores/shortcutSignals";
import { toastsAtom } from "@/stores/toast";
import { bootstrapPromptAtom } from "@/stores/obsidian";
import { restoreLayoutOnce } from "@/stores/layoutPersistence";
import { reattachFreeShells } from "@/stores/shellReattach";
import type { AvailableAgent } from "@/lib/types";
import { invoke } from "@/lib/tauri";
import { open } from "@tauri-apps/plugin-dialog";
import * as terminalService from "@/components/terminal/terminalService";

export function useOpenSession() {
  const openSession = useSetAtom(openSessionAction);
  const openTab = useSetAtom(openTabAction);
  const setLaunchMode = useSetAtom(sessionLaunchModeAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const freshSessions = useAtomValue(freshSessionsAtom);

  return function openFromSidebar(session: Session, placement: SessionPlacement = "focused") {
    const outcome = resolveSessionOpen({
      status: session.status,
      fresh: freshSessions.has(session.id),
      hasTerminal: terminalService.hasTerminal(session.id),
    });
    if (outcome === "transcript") {
      openTab({ tab: { id: `transcript-${session.id}`, type: "transcript", label: `Transcript: ${session.name}`, data: { sessionId: session.id } }, isPinned: true });
      return;
    }
    const result = openSession({ sessionId: session.id, placement, capacity: measurePaneCapacity() });
    if (result === "no-room") return;
    // The backend (pty.rs) swaps the "continue" sentinel for the stored
    // agent_internal_session_id, so reopening an idle session resumes its own conversation.
    if (outcome === "open-resume") setLaunchMode((prev) => ({ ...prev, [session.id]: "continue" }));
    setFocusZone("terminal");
    requestAnimationFrame(() => terminalService.focusActive());
  };
}

export function useSidebarController(collapsed: boolean) {
  const workspaces = useAtomValue(workspacesAtom);
  const setWorkspaces = useSetAtom(workspacesAtom);
  const addToast = useSetAtom(toastsAtom);
  const setActiveSessionId = useSetAtom(activeSessionIdAtom);
  const setLaunchMode = useSetAtom(sessionLaunchModeAtom);
  const addAndPlaceSession = useSetAtom(addAndPlaceSessionAction);
  const expandedFromAtom = useAtomValue(expandedWorkspaceIdsAtom);
  const setExpandedAtom = useSetAtom(expandedWorkspaceIdsAtom);
  const setBootstrapPrompt = useSetAtom(bootstrapPromptAtom);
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
  const setToggleSidebar = useSetAtom(toggleSidebarAtom);
  const focusedWorkspaceId = useAtomValue(focusedWorkspaceIdAtom);
  const setFocusedWorkspaceId = useSetAtom(focusedWorkspaceIdAtom);
  const loadWorkspaceDefaultPins = useSetAtom(loadWorkspaceDefaultPinsAtom);
  const setSelectedWorkspaceId = useSetAtom(selectedWorkspaceIdAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const activeSession = useAtomValue(activeSessionAtom);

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
      revealNewSessionInput(workspaces[0].id);
    } else {
      setProjectPickerOpen(true);
    }
  }, [triggerNewSession, workspaces.length]);

  useEffect(() => {
    if (consumeCounterSignal(appStore, triggerAddWorkspaceAtom)) void handleAddWorkspace();
  }, [triggerAddWorkspace]);

  useEffect(() => {
    invoke<Workspace[]>("get_workspaces")
      .then((ws) => {
        setWorkspaces(ws);
        // Initialize only on first hydration; later mounts keep whatever the
        // user toggled.
        if (ws.length > 0 && expandedFromAtom === null) {
          setExpandedAtom(new Set([ws[0].id]));
        }
        const restored = restoreLayoutOnce(ws);
        void restored.finally(() => appStore.set(workspacesHydratedAtom, true));
        // Separate chain: a hidden window throttles the frames the reattach waits for.
        void restored.then(() => reattachFreeShells());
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
      if (!zone) return;
      const selector = collapsed
        ? `[data-focus-zone='sidebar'] [data-icon-workspace-id="${ws.id}"]`
        : `[data-workspace-id="${ws.id}"]`;
      const el = document.querySelector(selector) as HTMLElement | null;
      const items = Array.from(zone.querySelectorAll<HTMLElement>("[data-nav-item]"));
      for (const item of items) item.removeAttribute("data-nav-selected");
      if (el) {
        el.setAttribute("data-nav-selected", "true");
        el.scrollIntoView({ block: "nearest" });
      }
      // Focus the sidebar zone (not the button) so arrow keys are handled by handleSidebarKeyDown
      zone.focus();
    });
  }, [jumpToProject.tick, workspaces.length]);

  // Acts at the press: expands a collapsed sidebar and hands the keyboard
  // to it, so the autoFocus input never takes focus while the zone says "terminal".
  function revealNewSessionInput(workspaceId: string) {
    if (collapsed) setToggleSidebar((n) => n + 1);
    setExpandedIds((prev) => new Set(prev).add(workspaceId));
    setAddingSessionFor(workspaceId);
    setFocusZoneDirect("sidebar");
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

  async function spawnSession(
    workspaceId: string,
    sessionName: string,
    agentId: string | null,
    launchOptions: LaunchOptions | null,
    envShells: EnvShellDef[] = [],
    placement: SessionPlacement = "focused",
    picks: SessionContextPicks = NO_PICKS,
  ) {
    try {
      const created = await invoke<Session>("create_session", {
        workspaceId,
        name: sessionName,
        agentId,
        launchOptions,
        envShells,
      });
      // Before placement: opening the session spawns the agent, which reads both at launch.
      const session = await attachSessionContext(created, picks);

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

  return {
    workspaces,
    activeSession,
    expandedIds,
    setExpandedIds,
    addingSessionFor,
    setAddingSessionFor,
    newSessionName,
    setNewSessionName,
    projectPickerOpen,
    setProjectPickerOpen,
    agentPicker,
    setAgentPicker,
    revealNewSessionInput,
    handleAddWorkspace,
    handleCreateSession,
    spawnSession,
  };
}

export type SidebarController = ReturnType<typeof useSidebarController>;
