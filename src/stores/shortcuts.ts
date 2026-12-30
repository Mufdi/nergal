import { atom } from "jotai";
import { invoke } from "@/lib/tauri";
import { appStore } from "./jotaiStore";
import { configAtom, settingsFocusOnOpenAtom, settingsOpenAtom } from "./config";
import { activeSessionIdAtom, activeWorkspaceAtom, workspacesAtom, freshSessionsAtom, sessionTabIdsAtom, paneLayoutAtom, paneCountAtom } from "./workspace";
import { cycleTabForFocusedPane, focusedShellId, nextTabForPane, paneWalk, type PaneDir } from "@/lib/paneLayout";
import { closeFocusedPaneAction, closeShellPaneAction, focusNeighborPaneAction, focusPaneAction, openInNewPaneAction, openShellPaneAction } from "./panes";
import { unplacedShellIdsAtom } from "./shellReattach";
import { measurePaneCapacity } from "@/components/terminal/paneRoom";
import * as terminalService from "@/components/terminal/terminalService";
import { findTarget } from "@/components/terminal/findState";
import {
  activeTabsAtom,
  activeTabAtom,
  activeTabIdAtom,
  closeTabAction,
  reopenTabAction,
  expandRightPanelAtom,
  activePanelViewAtom,
  tabStateMapAtom,
  currentSpecArtifactAtom,
  PANEL_CATEGORY_MAP,
  type Tab,
} from "./rightPanel";
import { terminalFullscreenAtom } from "./layout";
import { activityDrawerOpenAtom } from "./activity";
import { activeConflictedFilesAtom, refreshGitInfoAtom, renameBranchSignalAtom } from "./git";
import { activeSessionTasksAtom, clearCompletedTasksAtom } from "./tasks";
import { conflictsZenOpenAtom, selectedConflictFileMapAtom } from "./conflict";
import { gitChipModeAtom } from "./git";
import { applyTextSize } from "./textSize";
import { triggerShipAtom } from "./ship";
import { toggleMarkdownPreview } from "@/lib/markdownPreview";
import { toastsAtom } from "./toast";
import { toggleReadingMode } from "./readingMode";
import { markFeatureUsed, openGettingStarted } from "./onboarding";
import { focusWorktreeGateAtom, worktreeRequestsAtom } from "./worktreeGate";
import { softCloseSessionAction, undoSessionCloseAction, hasPendingSessionCloseAtom, REOPEN_TAB_DEFAULT_KEYS } from "./sessionTabs";
import { invoke as invokeCmd } from "@/lib/tauri";
import { scratchpadOpenAtom } from "./scratchpad";
import {
  browserCycleTabAction,
  browserSessionsAtom,
  browserToggleModeAction,
  localhostPortsAtom,
  portsPopoverOpenAtom,
} from "./browser";
import { tabCycleTarget } from "@/lib/browser/tabCycle";
import { stopIndicatedAgentsAction } from "./browserAgent";
import { notificationHistoryOpenAtom } from "./notifications";
import { obsidianEnabledAtom } from "./obsidian";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { quickCaptureOpenAtom } from "./quickCapture";
import { searchModalOpenAtom, searchScopeAtom } from "./search";
import { quakeOpenMapAtom, quakeShellsAtom, addAdHocShell, cycleQuakeShell } from "./quake";
import { clickupSyncStatusAtom } from "./clickup";
import { linearSyncStatusAtom } from "./linear";
import { applyKeymapOverrides, LEADER_DEFAULT_KEYS } from "@/lib/keymap";
import { shortcutHint } from "@/lib/shortcutHint";
import { provideShortcutHints } from "./shortcutHintSource";
import { isZenCovering } from "@/lib/zenCover";
import { zenModeAtom, prZenAtom } from "./zenMode";
import type { FocusZone } from "@/lib/focusZoneSync";
import { nextSidebarCursor } from "@/lib/sidebarCursor";

export type { FocusZone };

export interface ShortcutAction {
  id: string;
  label: string;
  keys: string;
  category: "navigation" | "session" | "panel" | "action";
  keywords: string[];
  handler: () => unknown;
  /// Absent = global (fires in every focus zone/ownership mode). "app" =
  /// yielded to the agent CLI when `keyboard_ownership` is "agent" and the
  /// terminal zone holds focus (Phase 3 dispatcher gate).
  scope?: "global" | "app";
  /// Which-key family for the leader popover grouping (surfaces/git/vault/session).
  group?: string;
}

export { type Tab };

export const focusZoneAtom = atom<FocusZone>("terminal");

/// One-shot: keyboard entry points raise it just before moving focus into the
/// sidebar so the key-hint strip can tell a keyboard entry from a click or the
/// launch focus.
export const sidebarKeyboardEntryAtom = atom(false);
export const previousNonTerminalZoneAtom = atom<FocusZone>("panel");
export const commandPaletteOpenAtom = atom(false);
/// Enter runs the highlighted action only while the palette is armed: an agent opens it unarmed,
/// so a stray keystroke of the user cannot run an action nobody chose.
export const paletteArmedAtom = atom(true);

export function togglePalette(target: typeof appStore): void {
  const open = target.get(commandPaletteOpenAtom);
  if (open && !target.get(paletteArmedAtom)) {
    target.set(paletteArmedAtom, true);
    return;
  }
  target.set(paletteArmedAtom, true);
  target.set(commandPaletteOpenAtom, !open);
}
export const closedTabsStackAtom = atom<Tab[]>([]);
export const CLOSED_TABS_MAX = 30;

export const toggleSidebarAtom = atom(0);
export const toggleRightPanelAtom = atom(0);
export const toggleActivityLogAtom = atom(0);
export const triggerNewSessionAtom = atom(0);
export const triggerAddWorkspaceAtom = atom(0);
export const triggerMergeAtom = atom(0);
export const triggerJumpToProjectAtom = atom<{ tick: number; index: number }>({ tick: 0, index: -1 });
export const triggerResumeSessionAtom = atom<string | null>(null);
/// Workspace that owns the session-numbers (1..9) currently displayed in the
/// sidebar. Set by Ctrl+Shift+N to the jumped-to workspace; cleared when focus
/// leaves the sidebar, at which point the numbers fall back to the workspace
/// that owns the active session.
export const focusedWorkspaceIdAtom = atom<string | null>(null);

function store() {
  return appStore;
}

/// Zen routing for the Git panel depends on the active chip — exported so
/// the GitPanel header button and the `leader 0` shortcut share one path
/// (the button used to always fire expand-zen-git, dead-ending on the
/// Conflicts chip — BUG-04 v0.2.0).
export function expandGitZen(sessionId: string) {
  const s = store();
  const chipMap = s.get(gitChipModeAtom);
  const chip = chipMap[sessionId] ?? "files";
  if (chip === "conflicts") {
    s.set(conflictsZenOpenAtom, (v) => !v);
    return;
  }
  if (chip === "prs") {
    // PRs chip owns the Zen target (it knows which PR is selected). The
    // workspaceId lets the chip filter its listener so other workspaces'
    // chips don't react to a Zen request meant for this one.
    const workspaces = s.get(workspacesAtom);
    const ws = workspaces.find((w) => w.sessions.some((sx) => sx.id === sessionId));
    if (!ws) return;
    document.dispatchEvent(new CustomEvent("nergal:expand-zen-pr", { detail: { workspaceId: ws.id } }));
    return;
  }
  document.dispatchEvent(new CustomEvent("nergal:expand-zen-git", { detail: { sessionId } }));
}

/// Workspace whose sessions currently show shortcut numbers. Prefers the
/// Ctrl+Shift+N-focused workspace while the sidebar still owns focus, otherwise
/// falls back to the workspace containing the active session.
function numericTargetWorkspace() {
  const s = store();
  const workspaces = s.get(workspacesAtom);
  const focusedId = s.get(focusedWorkspaceIdAtom);
  const zone = s.get(focusZoneAtom);
  if (zone === "sidebar" && focusedId) {
    const ws = workspaces.find((w) => w.id === focusedId);
    if (ws) return ws;
  }
  const active = s.get(activeWorkspaceAtom);
  if (active) return active;
  return workspaces.find((w) => w.sessions.length > 0) ?? null;
}

function switchToSession(index: number) {
  const s = store();
  const workspace = numericTargetWorkspace();
  if (!workspace) return;
  const sessions = workspace.sessions.filter((ses) => ses.status !== "completed");
  if (index >= sessions.length) return;
  const session = sessions[index];
  const fresh = s.get(freshSessionsAtom);
  if (!fresh.has(session.id) && !terminalService.hasTerminal(session.id)) {
    s.set(triggerResumeSessionAtom, session.id);
    return;
  }
  const alreadyActive = s.get(activeSessionIdAtom) === session.id;
  s.set(activeSessionIdAtom, session.id);
  // Selecting clears the "I'm browsing another workspace" state.
  s.set(focusedWorkspaceIdAtom, null);
  // Workspace's session-switch effect skips the first activation of a run and
  // a switch to the already-active session. A new terminal focuses itself on
  // mount, so only the already-active case needs an explicit focus.
  s.set(focusZoneAtom, "terminal");
  if (alreadyActive) terminalService.focusActive();
}

export function openPanel(type: Tab["type"], options: { focus?: boolean } = {}): void {
  const s = store();
  const tabs = s.get(activeTabsAtom);
  const lastOfType = [...tabs].reverse().find((t: Tab) => t.type === type);
  if (lastOfType) {
    s.set(activeTabIdAtom, lastOfType.id);
  } else {
    const sessionId = s.get(activeSessionIdAtom);
    if (sessionId) {
      s.set(tabStateMapAtom, (prev) => {
        const state = prev[sessionId] ?? { tabs: [], activeTabId: null, previewTabId: null };
        return { ...prev, [sessionId]: { ...state, activeTabId: null } };
      });
    }
  }
  s.set(activePanelViewAtom, type);
  s.set(expandRightPanelAtom, (prev: number) => prev + 1);
  if (options.focus !== false) globalThis.requestAnimationFrame?.(() => focusZone("panel"));
}

let agentInitiated = false;

export function isAgentInitiated(): boolean {
  return agentInitiated;
}

export function setTerminalFullscreen(next: boolean): void {
  store().set(terminalFullscreenAtom, next);
  void getCurrentWindow().setFullscreen(next).catch(() => {});
}

/// Runs a keyboard handler on behalf of an agent: handlers skip every step that moves the
/// keyboard focus or revives a closed session, so the keystrokes of the user stay where they are.
export function runAgentInitiated<T>(run: () => T): T {
  agentInitiated = true;
  try {
    return run();
  } finally {
    agentInitiated = false;
  }
}

/// False without a session, so the caller does not count the gesture as a use of the panel.
function togglePanel(type: Tab["type"], _label: string): boolean {
  const s = store();
  const reached = s.get(activeSessionIdAtom) !== null;
  const currentView = s.get(activePanelViewAtom);
  const currentActiveTab = s.get(activeTabAtom);

  if (currentActiveTab?.type === type || (currentView === type && !currentActiveTab)) {
    // Same panel pressed twice = close it. Clear the per-session view so the
    // layout-preset effect collapses the right panel and a later session
    // switch back doesn't auto-reopen this panel. Splitter-drag and the
    // generic Ctrl+Shift+B toggle deliberately don't clear the view (those
    // are "peek" interactions, not a close intent).
    if (currentView === type && !currentActiveTab) {
      s.set(activePanelViewAtom, null);
      // Shift focus before the preset collapses the panel, else activeElement
      // orphans to <body> (same constraint as Workspace.handleToggleRight).
      s.set(focusZoneAtom, "terminal");
      if (!agentInitiated) requestAnimationFrame(() => terminalService.focusActive());
    } else {
      s.set(toggleRightPanelAtom, (p: number) => p + 1);
    }
    return reached;
  }

  openPanel(type, { focus: !agentInitiated });
  return reached;
}

function getVisibleZones(): FocusZone[] {
  const zones: FocusZone[] = ["sidebar", "terminal"];
  if (document.querySelector("[data-focus-zone='panel']")) zones.push("panel");
  return zones;
}

function detectCurrentZone(): FocusZone {
  const active = document.activeElement;
  if (active?.closest("[data-focus-zone='quake']")) return "quake";
  if (active?.closest("[data-focus-zone='activity']")) return "activity";
  if (active?.closest("[data-focus-zone='panel']")) return "panel";
  if (active?.closest("[data-focus-zone='sidebar']")) return "sidebar";
  if (active?.closest("[data-focus-zone='terminal']")) return "terminal";
  // Fallback to stored zone
  return store().get(focusZoneAtom);
}

function blurTerminals() {
  document
    .querySelectorAll<HTMLElement>("[data-focus-zone='terminal'] textarea")
    .forEach((input) => input.blur());
}

function focusZone(zone: FocusZone) {
  if (agentInitiated) return;
  if (zone === "sidebar" && store().get(focusZoneAtom) !== "sidebar") {
    store().set(sidebarKeyboardEntryAtom, true);
  }
  store().set(focusZoneAtom, zone);

  const el = document.querySelector(`[data-focus-zone='${zone}']`) as HTMLElement | null;
  if (!el) return;

  if (zone === "terminal") {
    terminalService.focusActive("center", { force: true });
  } else if (zone === "quake") {
    terminalService.focusActive("quake", { force: true });
  } else {
    // Blur the terminal's input textarea first so it doesn't immediately
    // recapture focus after we move it to the target zone.
    blurTerminals();
    // Focus the deepest focusable container (e.g. file picker inside panel)
    const focusTarget = el.querySelector<HTMLElement>("[data-nav-container]") ?? el;
    focusTarget.focus();
    const items = focusTarget.querySelectorAll<HTMLElement>("[data-nav-item]");
    if (items.length === 0) {
      const outerItems = el.querySelectorAll<HTMLElement>("[data-nav-item]");
      for (const item of outerItems) item.removeAttribute("data-nav-selected");
      if (outerItems[0]) outerItems[0].setAttribute("data-nav-selected", "true");
    } else {
      for (const item of items) item.removeAttribute("data-nav-selected");
      if (items[0]) items[0].setAttribute("data-nav-selected", "true");
    }
  }
}

function focusPanelIfOpen() {
  const s = store();
  const panelEl = document.querySelector("[data-focus-zone='panel']");
  if (!panelEl) return;
  if (s.get(terminalFullscreenAtom)) return;
  if (isZenCovering(s.get(zenModeAtom), s.get(conflictsZenOpenAtom), s.get(prZenAtom))) return;
  // DOM truth, not focusZoneAtom: the atom goes stale when focus sits outside every zone.
  const active = document.activeElement;
  if (panelEl.contains(active)) return;
  // The plan/spec drawer is a sibling of the panel card, so it sits outside the zone element.
  if (active?.closest("[data-annotations-drawer]")) return;
  focusZone("panel");
}

/// Ctrl+} cycle: hidden→open+focus; visible+unfocused→focus;
/// visible+focused→hide (focus returns to the agent terminal). Visibility
/// is per-session, like the right panel's collapsed state.
function openTerminalFind() {
  const s = store();
  const zone = s.get(focusZoneAtom);
  const target = findTarget({
    zone,
    quakeEntryExists: terminalService.hasFindEntry("quake"),
    centerEntryExists: terminalService.hasFindEntry("center"),
  });
  if (!target) return;
  if (target === "center" && zone !== "terminal") s.set(focusZoneAtom, "terminal");
  terminalService.openTerminalFind(target);
}

export function showQuake(): boolean {
  const s = store();
  const sid = s.get(activeSessionIdAtom);
  if (!sid) return false;
  if (s.get(quakeOpenMapAtom)[sid] ?? false) {
    focusZone("quake");
    return true;
  }
  if ((s.get(quakeShellsAtom)[sid] ?? []).length === 0) {
    addAdHocShell(sid);
  }
  s.set(quakeOpenMapAtom, (prev) => ({ ...prev, [sid]: true }));
  // Mount happens on the atom flip; focus after the host exists.
  requestAnimationFrame(() => focusZone("quake"));
  return true;
}

export function toggleQuake(): boolean {
  const s = store();
  const sid = s.get(activeSessionIdAtom);
  if (!sid) {
    s.set(toastsAtom, {
      message: "Quake terminal",
      description: "No active session — shells belong to a session.",
      type: "info",
    });
    return false;
  }
  if ((s.get(quakeOpenMapAtom)[sid] ?? false) && s.get(focusZoneAtom) === "quake") {
    s.set(quakeOpenMapAtom, (prev) => ({ ...prev, [sid]: false }));
    focusZone("terminal");
    return true;
  }
  return showQuake();
}

/// Same cycle as the quake terminal: an open drawer without the keys gets them back before it closes.
function toggleActivityDrawer() {
  const s = store();
  const open = s.get(activityDrawerOpenAtom);
  if (open && !agentInitiated && detectCurrentZone() !== "activity") {
    // Not `focusZone`: it selects the first row, and here that is a task that `D` would delete.
    blurTerminals();
    s.set(focusZoneAtom, "activity");
    document.querySelector<HTMLElement>("[data-focus-zone='activity']")?.focus({ preventScroll: true });
    return;
  }
  s.set(activityDrawerOpenAtom, !open);
}

function navigateItems(direction: "up" | "down") {
  const zone = detectCurrentZone();
  // The drawer moves its own cursor, over rows that take no focus.
  if (zone === "terminal" || zone === "activity") return;

  const container = document.querySelector(`[data-focus-zone='${zone}']`) as HTMLElement | null;
  if (!container) return;

  const items = Array.from(container.querySelectorAll<HTMLElement>("[data-nav-item]"));
  if (items.length === 0) return;

  if (zone === "sidebar") {
    const next = nextSidebarCursor(items.map((item) => item.dataset.navSelected === "true"), direction);
    for (const item of items) item.removeAttribute("data-nav-selected");
    items[next].setAttribute("data-nav-selected", "true");
    items[next].scrollIntoView({ block: "nearest" });
    return;
  }

  const active = document.activeElement as HTMLElement;
  const currentItem = active?.closest("[data-nav-item]") as HTMLElement | null;
  const currentIdx = currentItem ? items.indexOf(currentItem) : -1;

  let nextIdx: number;
  if (currentIdx === -1) {
    nextIdx = direction === "down" ? 0 : items.length - 1;
  } else {
    nextIdx = direction === "down"
      ? (currentIdx + 1) % items.length
      : (currentIdx - 1 + items.length) % items.length;
  }
  items[nextIdx].focus();
  items[nextIdx].scrollIntoView({ block: "nearest" });
}

function cycleTarget(zone: string) {
  const s = store();
  const sessionId = s.get(activeSessionIdAtom);
  const tabCount = sessionId ? (s.get(browserSessionsAtom)[sessionId]?.tabs.length ?? 0) : 0;
  const inChrome = typeof document !== "undefined" && document.activeElement?.closest("[data-browser-host]") != null;
  return tabCycleTarget(zone, inChrome, tabCount);
}

function cycleBrowserTab(direction: 1 | -1) {
  const s = store();
  const sessionId = s.get(activeSessionIdAtom);
  if (sessionId) s.set(browserCycleTabAction, { sessionId, direction });
}

function nextTab() {
  const zone = store().get(focusZoneAtom);
  switch (cycleTarget(zone)) {
    case "quake":
      cycleQuakeShell(1);
      break;
    case "browser":
      cycleBrowserTab(1);
      break;
    case "panel":
      nextPanelTab();
      break;
    default:
      nextSessionTab();
  }
}

function prevTab() {
  const zone = store().get(focusZoneAtom);
  switch (cycleTarget(zone)) {
    case "quake":
      cycleQuakeShell(-1);
      break;
    case "browser":
      cycleBrowserTab(-1);
      break;
    case "panel":
      prevPanelTab();
      break;
    default:
      prevSessionTab();
  }
}

function cycleSessionTabInPanes(dir: PaneDir) {
  const s = store();
  const next = cycleTabForFocusedPane(s.get(sessionTabIdsAtom), s.get(paneLayoutAtom), dir);
  if (next) s.set(activeSessionIdAtom, next);
}

function walkFocus(dir: PaneDir) {
  const s = store();
  const stored = s.get(focusZoneAtom);
  // The drawer sits under the terminal, so the walk leaves it from there.
  const zone = stored === "activity" ? "terminal" : stored;
  const walk = paneWalk(s.get(paneLayoutAtom), zone, dir);
  if (walk.kind === "pane") {
    s.set(focusPaneAction, walk.index);
    focusZone("terminal");
    return;
  }
  const zones = getVisibleZones();
  const idx = zones.indexOf(zone);
  const target = dir === 1 ? (idx + 1) % zones.length : idx <= 0 ? zones.length - 1 : idx - 1;
  focusZone(zones[target]);
}

function focusPaneBeside(dir: PaneDir) {
  if (store().set(focusNeighborPaneAction, dir)) focusZone("terminal");
}

function openNextTabInPane() {
  const s = store();
  const tab = nextTabForPane(s.get(sessionTabIdsAtom), s.get(paneLayoutAtom));
  if (!tab) {
    s.set(toastsAtom, { message: "No other open tab to show in a new pane", type: "info" });
    return false;
  }
  const result = s.set(openInNewPaneAction, { sessionId: tab, capacity: measurePaneCapacity() });
  if (result === "no-room") return false;
  focusZone("terminal");
  return true;
}

export function openShellPane(): boolean {
  const s = store();
  const [waiting] = s.get(unplacedShellIdsAtom);
  const result = s.set(openShellPaneAction, {
    shellId: waiting ?? crypto.randomUUID(),
    capacity: measurePaneCapacity(),
  });
  if (result === "no-room") return false;
  if (waiting) s.set(unplacedShellIdsAtom, (ids) => ids.filter((id) => id !== waiting));
  focusZone("terminal");
  return true;
}

function closeFocusedShellPane(): boolean {
  const s = store();
  const shellId = focusedShellId(s.get(paneLayoutAtom));
  if (shellId === null || s.get(focusZoneAtom) !== "terminal") return false;
  s.set(closeShellPaneAction, shellId);
  if (!agentInitiated) terminalService.focusActive();
  return true;
}

function closeFocusedPane() {
  const s = store();
  if (s.get(paneCountAtom) < 2) return;
  s.set(closeFocusedPaneAction);
  if (!agentInitiated && s.get(focusZoneAtom) === "terminal") terminalService.focusActive();
}

function nextSessionTab() {
  const s = store();
  if (s.get(paneCountAtom) >= 2) return cycleSessionTabInPanes(1);
  const tabIds = s.get(sessionTabIdsAtom);
  const activeId = s.get(activeSessionIdAtom);
  if (tabIds.length === 0) return;
  const idx = tabIds.indexOf(activeId ?? "");
  // When the active session isn't in the tab bar (e.g. user jumped workspaces
  // without opening a tab), landing on the first tab is the least surprising
  // behavior rather than staying on a non-tab session.
  const next = idx < 0 ? 0 : (idx + 1) % tabIds.length;
  s.set(activeSessionIdAtom, tabIds[next]);
}

function prevSessionTab() {
  const s = store();
  if (s.get(paneCountAtom) >= 2) return cycleSessionTabInPanes(-1);
  const tabIds = s.get(sessionTabIdsAtom);
  const activeId = s.get(activeSessionIdAtom);
  if (tabIds.length === 0) return;
  const idx = tabIds.indexOf(activeId ?? "");
  const prev = idx < 0 ? tabIds.length - 1 : (idx <= 0 ? tabIds.length - 1 : idx - 1);
  s.set(activeSessionIdAtom, tabIds[prev]);
}

/// Cycle the right panel across both document tabs AND the standalone view
/// panel (ClickUp / git / diff / specs / …). The view panel occupies a virtual
/// slot after the tabs; landing on it clears the active tab so RightPanel falls
/// through to render `activePanelView`. Without this slot, once a document tab
/// was open the view panel became unreachable via Ctrl+Tab.
function cyclePanelTab(dir: 1 | -1) {
  const s = store();
  const tabs = s.get(activeTabsAtom);
  const view = s.get(activePanelViewAtom);
  const activeId = s.get(activeTabIdAtom);
  // Only "tool" view panels (ClickUp / git / diff / browser — the view IS the
  // content) get a cycle slot. "document" panels (spec / file / plan) are
  // launcher lists for document tabs, not a persistent cycle target — including
  // them surfaced a ghost "new list" slot while a document of that type was open.
  const includeView = view && PANEL_CATEGORY_MAP[view] === "tool";
  const slots = tabs.length + (includeView ? 1 : 0);
  if (slots === 0) return;
  // Current slot: a real document tab, or the view slot when no tab is active.
  let cur = tabs.findIndex((t) => t.id === activeId);
  if (cur < 0) cur = includeView ? tabs.length : 0;
  const next = (cur + dir + slots) % slots;
  s.set(activeTabIdAtom, includeView && next === tabs.length ? null : tabs[next].id);
}

function nextPanelTab() {
  cyclePanelTab(1);
}

function prevPanelTab() {
  cyclePanelTab(-1);
}

function closeCurrentTab() {
  const s = store();
  const zone = s.get(focusZoneAtom);
  if (zone === "panel") {
    const activeId = s.get(activeTabIdAtom);
    if (activeId) {
      s.set(closeTabAction, activeId);
      return;
    }
    // No document tab active → a standalone "tool" view panel (ClickUp / git /
    // …) is showing. Ctrl+W closes it, falling back to the last doc tab if any.
    const view = s.get(activePanelViewAtom);
    if (view && PANEL_CATEGORY_MAP[view] === "tool") {
      const tabs = s.get(activeTabsAtom);
      if (tabs.length > 0) s.set(activeTabIdAtom, tabs[tabs.length - 1].id);
      s.set(activePanelViewAtom, null);
    }
    return;
  }
  if (zone === "activity") {
    s.set(activityDrawerOpenAtom, false);
    return;
  }
  // Terminal/sidebar zones close the active session tab via soft-close: the
  // PTY stays alive for SOFT_CLOSE_TTL_MS so Ctrl+Shift+T (or the toast's
  // Undo button) can restore it instantly. Mirrors how Ctrl+Tab cycles
  // session-tabs vs panel-tabs based on focused zone.
  if (closeFocusedShellPane()) return;
  const activeSessionId = s.get(activeSessionIdAtom);
  if (activeSessionId) s.set(softCloseSessionAction, activeSessionId);
}

function reopenLastTab() {
  const s = store();
  const zone = s.get(focusZoneAtom);
  // In terminal/sidebar zones prefer reviving a soft-closed session if one
  // is still in its TTL window; only fall through to panel-tab reopen when
  // no session is pending. The panel zone prefers panel tabs, but the Undo
  // toast advertises this binding, so with no panel tab to reopen it revives
  // the session instead of doing nothing.
  const panelTabWaiting = zone === "panel" && s.get(closedTabsStackAtom).length > 0;
  if (!agentInitiated && !panelTabWaiting && s.get(hasPendingSessionCloseAtom)) {
    s.set(undoSessionCloseAction);
    return;
  }
  s.set(reopenTabAction);
}

export const shortcutRegistryAtom = atom<ShortcutAction[]>([
  // -- Navigation --
  // No-op: the dispatcher's leader state machine (Phase 3) owns activation
  // and continuation resolution. The entry exists so the leader key is
  // visible/rebindable in the palette and Settings → Keymap.
  { id: "leader", label: "Leader key", keys: LEADER_DEFAULT_KEYS, category: "navigation", keywords: ["leader", "chord", "which-key", "prefix"], handler: () => false },
  { id: "toggle-sidebar", label: "Toggle Sidebar", keys: "ctrl+b", category: "navigation", keywords: ["sidebar", "left", "panel"], scope: "app", handler: () => store().set(toggleSidebarAtom, (p: number) => p + 1) },
  // Leader alias for the sidebar: in agent mode with terminal focus Ctrl+B
  // yields to the PTY (scope app), so this chord keeps the sidebar reachable
  // from any zone in both ownership modes (user request post-walk 2026-07-03).
  { id: "toggle-sidebar-leader", label: "Toggle Sidebar", keys: "leader shift+b", category: "navigation", keywords: ["sidebar", "left", "panel"], group: "surfaces", handler: () => store().set(toggleSidebarAtom, (p: number) => p + 1) },
  { id: "toggle-right-panel", label: "Toggle Right Panel", keys: "ctrl+shift+b", category: "navigation", keywords: ["right", "panel"], handler: () => store().set(toggleRightPanelAtom, (p: number) => p + 1) },
  { id: "focus-left", label: "Focus Left", keys: "alt+arrowleft", category: "navigation", keywords: ["move", "focus", "left"], handler: () => walkFocus(-1) },
  { id: "focus-right", label: "Focus Right", keys: "alt+arrowright", category: "navigation", keywords: ["move", "focus", "right"], handler: () => walkFocus(1) },
  { id: "focus-terminal", label: "Focus Terminal", keys: "ctrl+ñ", category: "navigation", keywords: ["terminal", "pty", "cli"], handler: () => focusZone("terminal") },
  { id: "focus-panel", label: "Focus Right Panel", keys: "ctrl+{", category: "navigation", keywords: ["panel", "right", "focus"], handler: focusPanelIfOpen },
  // Matched by a dedicated handler in useKeyboardShortcuts (the `}` glyph is
  // layout-dependent, so it needs key+code dual matching that parseKeys
  // can't express). Listed here for the command palette.
  { id: "toggle-quake", label: "Toggle Quake Terminal", keys: "ctrl+}", category: "navigation", keywords: ["quake", "shell", "shells", "environment", "terminal"], handler: toggleQuake },
  // Matched by a dedicated handler in useKeyboardShortcuts: real Alt only, so
  // AltGr-typed `}` never opens a pane. Listed here for the command palette.
  { id: "open-shell-pane", label: "Open Shell Pane", keys: "alt+}", category: "navigation", keywords: ["shell", "pane", "terminal", "split", "bash"], handler: openShellPane },
  { id: "toggle-ports", label: "Toggle Ports", keys: "leader o", category: "navigation", group: "surfaces", keywords: ["ports", "localhost", "dev", "server", "kill"], handler: () => {
    const s = store();
    if (s.get(localhostPortsAtom).length === 0) {
      s.set(toastsAtom, { message: "No dev servers detected", type: "info" });
      return;
    }
    s.set(portsPopoverOpenAtom, (p) => !p);
  } },
  { id: "browser-agent-stop", label: "Stop Browser Agent", keys: "leader k", category: "panel", group: "surfaces", keywords: ["browser", "agent", "stop", "revoke", "access", "kill"], handler: () => { void store().set(stopIndicatedAgentsAction).catch(() => {}); } },
  { id: "toggle-notifications", label: "Toggle Notification History", keys: "leader h", category: "navigation", group: "surfaces", keywords: ["notifications", "history", "toasts", "alerts", "log", "bell"], handler: () => store().set(notificationHistoryOpenAtom, (p) => !p) },
  { id: "toggle-reading-mode", label: "Toggle Reading Mode", keys: "leader f", category: "navigation", group: "surfaces", keywords: ["reading", "read", "focus", "width", "narrow", "column", "zen"], handler: () => toggleReadingMode(store(), store().get(focusZoneAtom)) },
  { id: "toggle-markdown-preview", label: "Toggle Markdown Preview", keys: "leader shift+m", category: "panel", group: "surfaces", keywords: ["markdown", "preview", "source", "render"], handler: () => toggleMarkdownPreview() },
  { id: "nav-up", label: "Navigate Up", keys: "alt+arrowup", category: "navigation", keywords: ["navigate", "up", "item"], scope: "app", handler: () => navigateItems("up") },
  { id: "nav-down", label: "Navigate Down", keys: "alt+arrowdown", category: "navigation", keywords: ["navigate", "down", "item"], scope: "app", handler: () => navigateItems("down") },

  // -- Session --
  { id: "session-1", label: "Switch to Session 1", keys: "ctrl+1", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(0) },
  { id: "session-2", label: "Switch to Session 2", keys: "ctrl+2", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(1) },
  { id: "session-3", label: "Switch to Session 3", keys: "ctrl+3", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(2) },
  { id: "session-4", label: "Switch to Session 4", keys: "ctrl+4", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(3) },
  { id: "session-5", label: "Switch to Session 5", keys: "ctrl+5", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(4) },
  { id: "session-6", label: "Switch to Session 6", keys: "ctrl+6", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(5) },
  { id: "session-7", label: "Switch to Session 7", keys: "ctrl+7", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(6) },
  { id: "session-8", label: "Switch to Session 8", keys: "ctrl+8", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(7) },
  { id: "session-9", label: "Switch to Session 9", keys: "ctrl+9", category: "session", keywords: ["session", "switch"], handler: () => switchToSession(8) },
  { id: "new-session", label: "New Session", keys: "leader n", category: "session", group: "session", keywords: ["create", "session", "new"], handler: () => store().set(triggerNewSessionAtom, (p: number) => p + 1) },
  { id: "focus-worktree-gate", label: "Focus Worktree Request", keys: "leader g", category: "navigation", group: "session", keywords: ["worktree", "request", "gate", "approve", "focus", "popup"], handler: () => {
    const s = store();
    if (s.get(worktreeRequestsAtom).length > 0) s.set(focusWorktreeGateAtom, (p: number) => p + 1);
  } },
  { id: "close-session", label: "Close Active Session", keys: "leader w", category: "session", group: "session", keywords: ["session", "close", "soft-close"], handler: () => {
    if (closeFocusedShellPane()) return;
    const s = store();
    const sid = s.get(activeSessionIdAtom);
    if (sid) s.set(softCloseSessionAction, sid);
  } },
  { id: "focus-pane-left", label: "Focus Pane Left", keys: "leader arrowleft", category: "session", group: "session", keywords: ["pane", "focus", "left", "split"], handler: () => focusPaneBeside(-1) },
  { id: "focus-pane-right", label: "Focus Pane Right", keys: "leader arrowright", category: "session", group: "session", keywords: ["pane", "focus", "right", "split"], handler: () => focusPaneBeside(1) },
  { id: "open-tab-in-pane", label: "Open Next Tab in New Pane", keys: "leader i", category: "session", group: "session", keywords: ["pane", "split", "open", "tab", "side"], handler: openNextTabInPane },
  { id: "close-pane", label: "Close Pane", keys: "leader u", category: "session", group: "session", keywords: ["pane", "split", "close"], handler: closeFocusedPane },
  { id: "project-1", label: "Jump to Project 1", keys: "ctrl+shift+1", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 0 }) },
  { id: "project-2", label: "Jump to Project 2", keys: "ctrl+shift+2", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 1 }) },
  { id: "project-3", label: "Jump to Project 3", keys: "ctrl+shift+3", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 2 }) },
  { id: "project-4", label: "Jump to Project 4", keys: "ctrl+shift+4", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 3 }) },
  { id: "project-5", label: "Jump to Project 5", keys: "ctrl+shift+5", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 4 }) },
  { id: "project-6", label: "Jump to Project 6", keys: "ctrl+shift+6", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 5 }) },
  { id: "project-7", label: "Jump to Project 7", keys: "ctrl+shift+7", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 6 }) },
  { id: "project-8", label: "Jump to Project 8", keys: "ctrl+shift+8", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 7 }) },
  { id: "project-9", label: "Jump to Project 9", keys: "ctrl+shift+9", category: "navigation", keywords: ["project", "workspace", "jump"], handler: () => store().set(triggerJumpToProjectAtom, { tick: Date.now(), index: 8 }) },
  { id: "add-workspace", label: "Add Workspace", keys: "leader shift+w", category: "session", group: "session", keywords: ["workspace", "add", "folder"], handler: () => store().set(triggerAddWorkspaceAtom, (p: number) => p + 1) },

  // -- Panel (tabs) --
  { id: "next-tab", label: "Next Tab", keys: "ctrl+tab", category: "panel", keywords: ["tab", "next", "session"], handler: nextTab },
  { id: "prev-tab", label: "Previous Tab", keys: "ctrl+shift+tab", category: "panel", keywords: ["tab", "previous", "prev", "session"], handler: prevTab },
  { id: "save-file", label: "Save File", keys: "ctrl+s", category: "action", keywords: ["save", "file", "write"], scope: "app", handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:save-file"));
  }},
  { id: "close-tab", label: "Close Active Tab (panel tab or session, by focused zone)", keys: "ctrl+w", category: "panel", keywords: ["tab", "close", "session"], scope: "app", handler: closeCurrentTab },
  { id: "reopen-tab", label: "Reopen Last Closed (session if pending, else panel tab)", keys: REOPEN_TAB_DEFAULT_KEYS, category: "panel", keywords: ["tab", "reopen", "undo", "session"], handler: reopenLastTab },
  { id: "open-plan", label: "Open Plan Panel", keys: "ctrl+shift+p", category: "panel", keywords: ["plan", "panel"], handler: () => togglePanel("plan", "Plan") },
  { id: "open-files", label: "Open Files Panel", keys: "leader shift+f", category: "panel", group: "surfaces", keywords: ["files", "modified", "panel"], handler: () => togglePanel("file", "Files") },
  { id: "terminal-find", label: "Find in Terminal", keys: "ctrl+shift+f", category: "action", keywords: ["find", "search", "terminal", "scrollback"], handler: openTerminalFind },
  { id: "open-diff", label: "Open Diff Panel", keys: "ctrl+shift+d", category: "panel", keywords: ["diff", "changes", "panel"], handler: () => togglePanel("diff", "Diff") },
  { id: "open-spec", label: "Open Spec Panel", keys: "ctrl+shift+s", category: "panel", keywords: ["spec", "openspec", "panel"], handler: () => togglePanel("spec", "Spec") },
  { id: "open-git", label: "Open Git Panel", keys: "ctrl+shift+g", category: "panel", keywords: ["git", "branch", "panel"], handler: () => togglePanel("git", "Git") },
  { id: "open-browser", label: "Open Browser Panel", keys: "leader b", category: "panel", group: "surfaces", keywords: ["browser", "preview", "web", "iframe", "localhost", "panel"], handler: () => togglePanel("browser", "Browser") },
  { id: "open-obsidian-finder", label: "Open Obsidian Panel", keys: "ctrl+shift+o", category: "panel", keywords: ["obsidian", "vault", "notes", "finder", "search", "panel"], handler: () => {
    const s = store();
    const ws = s.get(activeWorkspaceAtom);
    if (!ws) {
      s.set(toastsAtom, {
        message: "Obsidian panel",
        description: "No active session — open one to resolve the target vault.",
        type: "info",
      });
      return false;
    }
    if (!s.get(obsidianEnabledAtom)) {
      s.set(toastsAtom, {
        message: "Obsidian not configured for this workspace",
        description: `Set vault_root for ${ws.name} in Settings → Obsidian Integration.`,
        type: "info",
      });
      return false;
    }
    return togglePanel("obsidiannote", "Obsidian");
  }},
  // ctrl+shift+u is reserved by IBus (Linux unicode input) — never bind it.
  { id: "open-clickup", label: "Open ClickUp Panel", keys: "leader c", category: "panel", group: "surfaces", keywords: ["clickup", "tasks", "issues", "tracker", "panel"], handler: () => {
    const s = store();
    // Only block on a CONFIRMED tokenless state. `null` (status not resolved
    // yet) and `idle`/`syncing` are the startup window — open the panel and let
    // it show "Waiting for the first sync…" instead of a false "no token" toast.
    if (s.get(clickupSyncStatusAtom)?.state === "no_token") {
      s.set(toastsAtom, {
        message: "ClickUp panel",
        description: "No token configured — set it in Settings → ClickUp.",
        type: "info",
      });
      return false;
    }
    return togglePanel("clickup", "ClickUp");
  }},
  { id: "browser-focus-url", label: "Focus Browser URL Bar", keys: "ctrl+l", category: "panel", keywords: ["browser", "url", "focus", "address"], scope: "app", handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:browser-focus-url"));
  }},
  { id: "toggle-file-picker", label: "Toggle File Picker", keys: "ctrl+shift+k", category: "panel", keywords: ["file", "picker", "browse", "explorer"], handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:toggle-file-picker"));
  }},
  { id: "toggle-activity", label: "Toggle Activity Drawer", keys: "leader a", category: "panel", group: "surfaces", keywords: ["activity", "log", "timeline", "drawer"], handler: toggleActivityDrawer },
  { id: "open-linear", label: "Open Linear Panel", keys: "leader l", category: "panel", group: "surfaces", keywords: ["linear", "issues", "tracker", "panel"], handler: () => {
    const s = store();
    if (s.get(linearSyncStatusAtom)?.state === "no_key") {
      s.set(toastsAtom, {
        message: "Linear panel",
        description: "No API key configured — set it in Settings → Linear.",
        type: "info",
      });
      return false;
    }
    return togglePanel("linear", "Linear");
  }},
  { id: "open-crosssession", label: "Open Cross-session Panel", keys: "leader x", category: "panel", group: "surfaces", keywords: ["cross", "session", "messages", "agent", "panel", "threads"], handler: () => {
    const s = store();
    if (!s.get(configAtom).cross_session?.enabled) {
      s.set(toastsAtom, {
        message: "Cross-session messaging",
        description: "Disabled — enable it in Settings → MCP.",
        type: "info",
      });
      return false;
    }
    return togglePanel("crosssession", "Cross-session");
  }},
  { id: "open-agent-activity", label: "Open Agent Activity", keys: "leader shift+a", category: "panel", group: "surfaces", keywords: ["agent", "activity", "ctl", "log", "control"], handler: () => togglePanel("agentactivity", "Agent activity") },
  { id: "open-artifacts", label: "Open Artifacts Panel", keys: "", category: "panel", keywords: ["artifacts", "claude", "publish", "page"], handler: () => togglePanel("artifacts", "Artifacts") },
  { id: "toggle-scratchpad", label: "Toggle Scratchpad", keys: "leader s", category: "panel", group: "surfaces", keywords: ["scratchpad", "notes", "scratch", "buffer"], handler: () => store().set(scratchpadOpenAtom, (prev: boolean) => !prev) },
  { id: "obsidian-quick-capture", label: "Quick Capture to Obsidian", keys: "leader q", category: "action", group: "vault", keywords: ["obsidian", "vault", "capture", "inbox", "note"], handler: () => {
    const s = store();
    const ws = s.get(activeWorkspaceAtom);
    if (!ws) {
      s.set(toastsAtom, {
        message: "Quick capture needs an active session",
        description: "Open a session — captures route to that workspace's vault.",
        type: "info",
      });
      return false;
    }
    if (!s.get(obsidianEnabledAtom)) {
      s.set(toastsAtom, {
        message: "Obsidian not configured for this workspace",
        description: `Set vault_root for ${ws.name} in Settings → Obsidian Integration.`,
        type: "info",
      });
      return false;
    }
    s.set(quickCaptureOpenAtom, (prev: boolean) => !prev);
  }},
  // "Open in Obsidian" is a surface-scoped bare-letter verb (`o`), handled
  // component-locally in ObsidianNoteView — NOT a global combo. Freeing
  // ctrl+shift+v here lets it reach the terminal's paste handler.
  { id: "obsidian-vault-search", label: "Search the Vault", keys: "leader v", category: "action", group: "vault", keywords: ["obsidian", "vault", "search", "find", "ask", "note"], handler: () => {
    const s = store();
    const ws = s.get(activeWorkspaceAtom);
    if (!ws) {
      s.set(toastsAtom, {
        message: "Search the Vault",
        description: "No active session — open one to resolve the target vault.",
        type: "info",
      });
      return false;
    }
    if (!s.get(obsidianEnabledAtom)) {
      s.set(toastsAtom, {
        message: "Obsidian not configured for this workspace",
        description: `Set vault_root for ${ws.name} in Settings → Obsidian Integration.`,
        type: "info",
      });
      return false;
    }
    s.set(searchScopeAtom, { kind: "vault" });
    s.set(searchModalOpenAtom, true);
  }},
  { id: "toggle-annotations", label: "Toggle Annotations Drawer", keys: "leader d", category: "panel", group: "surfaces", keywords: ["annotations", "drawer", "comments", "plan"], handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:toggle-annotations-drawer"));
  }},

  // -- Plan review (contextual — only active during pending_review) --
  // Approve (A) / global comment (C) / clear annotations (X, swal-confirmed) are
  // bare-letter verbs scoped to the plan/spec surface (patterns.md §1/§8) —
  // handled component-locally in PlanPanel/SpecPanel, not here. Entering
  // annotation mode keeps its modifier (Ctrl+Shift+H) since it's triggered from
  // outside the engaged state. Ctrl+Shift+R stays global: it's multi-context
  // (conflict resolve / PR annotations / plan revise), not plan-only.
  { id: "revise-or-resolve", label: "Revise Plan / Resolve Conflict / Apply PR Annotations (contextual)", keys: "ctrl+shift+r", category: "action", keywords: ["revise", "plan", "review", "reject", "feedback", "resolve", "conflict", "apply", "pr", "claude"], handler: () => {
    const s = store();
    const activeTab = s.get(activeTabAtom);
    const conflicted = s.get(activeConflictedFilesAtom);
    const sid = s.get(activeSessionIdAtom);
    if (sid && conflicted.length > 0) {
      const chipMap = s.get(gitChipModeAtom);
      const currentChip = chipMap[sid] ?? "files";
      // Already on the Conflicts chip → forward to the panel's own resolver.
      if (currentChip === "conflicts" && activeTab?.type === "git") {
        document.dispatchEvent(new CustomEvent("nergal:resolve-conflict-active-tab"));
        return;
      }
      s.set(selectedConflictFileMapAtom, (prev) => ({ ...prev, [sid]: conflicted[0] }));
      s.set(gitChipModeAtom, (prev) => ({ ...prev, [sid]: "conflicts" }));
      document.dispatchEvent(new CustomEvent("nergal:open-first-conflict", { detail: { path: conflicted[0] } }));
      return;
    }
    // PR context — dispatch apply-pr-annotations so the active PrViewer (chip
    // body or PR Zen) sends its annotations to the owning session terminal.
    // PrViewer's listener no-ops if there are no annotations or the owning
    // session isn't active, so the shortcut is safe to fire from anywhere.
    if (sid) {
      const chipMap = s.get(gitChipModeAtom);
      const currentChip = chipMap[sid] ?? "files";
      if (currentChip === "prs") {
        document.dispatchEvent(new CustomEvent("nergal:apply-pr-annotations"));
        return;
      }
    }
    // The plan/spec surface can be an active document tab OR the standalone
    // view panel (activeTab is null then) — cover both so Ctrl+Shift+R works
    // in the plan panel regardless of how it's mounted.
    const panelView = s.get(activePanelViewAtom);
    if (
      activeTab?.type === "plan" || activeTab?.type === "spec"
      || panelView === "plan" || panelView === "spec"
    ) {
      document.dispatchEvent(new CustomEvent("nergal:revise-plan"));
    }
  }},
  { id: "toggle-translation", label: "Translate Document", keys: "leader j", category: "panel", group: "surfaces", keywords: ["translate", "translation", "language", "spanish", "plan", "spec", "note", "preview"], handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:toggle-translation"));
  }},
  { id: "toggle-annotation-mode", label: "Toggle Annotation Mode", keys: "ctrl+shift+h", category: "action", keywords: ["annotate", "annotation", "keyboard", "plan", "review", "highlight"], handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:toggle-annotation-mode"));
  }},

  { id: "expand-zen", label: "Expand active panel to Zen", keys: "leader 0", category: "navigation", group: "surfaces", keywords: ["zen", "expand", "maximize", "fullscreen", "browser", "floating"], handler: () => {
    const s = store();
    const sessionId = s.get(activeSessionIdAtom);
    if (!sessionId) return;
    const tab = s.get(activeTabAtom);
    const panelView = s.get(activePanelViewAtom);
    // Resolve the effective panel kind: an active tab wins, otherwise the
    // standalone panel view (e.g. Git panel opened via Ctrl+Shift+G with
    // no tab) drives the Zen target. Without this fallback the Files /
    // Conflicts chips can't trigger Zen because no tab is ever created.
    const panelType = tab?.type ?? panelView;
    if (!panelType) return;
    if (panelType === "browser") {
      s.set(browserToggleModeAction, sessionId);
      return;
    }
    if (panelType === "diff" || panelType === "file") {
      const filePath = tab?.data?.path as string | undefined;
      if (filePath) document.dispatchEvent(new CustomEvent("nergal:expand-zen", { detail: { filePath, sessionId } }));
      return;
    }
    if (panelType === "git") {
      expandGitZen(sessionId);
    }
  }},
  { id: "fullscreen-terminal", label: "Fullscreen Terminal", keys: "ctrl+enter", category: "navigation", keywords: ["fullscreen", "terminal", "maximize", "zen", "collapse"], handler: () => {
    setTerminalFullscreen(!store().get(terminalFullscreenAtom));
    focusZone("terminal");
  }},

  // -- Action --
  { id: "open-ide", label: "Open in IDE", keys: "leader e", category: "action", group: "surfaces", keywords: ["ide", "editor", "vscode", "zed"], handler: () => {
    const sid = store().get(activeSessionIdAtom);
    if (!sid) return;
    const config = store().get(configAtom);
    const editorId = config.preferred_editor || "zed";
    const tab = store().get(activeTabAtom);
    let filePath: string | null = null;
    let specChangeName: string | null = null;
    let specArtifactPath: string | null = null;

    if (tab?.type === "diff" || tab?.type === "file" || tab?.type === "plan") {
      filePath = (tab.data?.path as string) ?? null;
    } else if (tab?.type === "spec") {
      const specCtx = store().get(currentSpecArtifactAtom);
      if (specCtx) {
        specChangeName = specCtx.changeName;
        specArtifactPath = specCtx.artifactPath;
      }
    }

    invoke("open_in_editor", { sessionId: sid, editorId, filePath, specChangeName, specArtifactPath }).catch(() => {});
  }},
  // Local-merge shortcut intentionally removed — user's flow is Ship-driven;
  // local merge is a rare GitPanel button click. The `triggerMergeAtom` export
  // stays in case other surfaces want to invoke programmatically.
  // Commit shortcut intentionally removed — committing requires a message,
  // and the GitPanel textarea already binds Ctrl+Enter locally for that flow.
  { id: "ship-session", label: "Ship (commit + push + PR)", keys: "ctrl+shift+enter", category: "action", keywords: ["ship", "pr", "push", "commit", "deploy", "yeet"], handler: () => {
    const s = store();
    const byAgent = isAgentInitiated();
    const sid = s.get(activeSessionIdAtom);
    if (!sid) {
      s.set(toastsAtom, { message: "Ship", description: "No active session", type: "info" });
      return false;
    }
    if (!(s.get(activeWorkspaceAtom)?.is_git ?? true)) {
      s.set(toastsAtom, { message: "Ship", description: "Not a git workspace — use \"Init git\" in the Git panel first.", type: "info" });
      return false;
    }
    // Pre-check before opening the modal: don't make the user open and
    // dismiss an empty Ship dialog when there's nothing to do. Open the
    // dialog only when there's actually something to ship (commits in
    // base..HEAD, staged changes, OR unstaged work that could be staged).
    Promise.all([
      invokeCmd<{ commits: unknown[]; staged_count: number }>("get_pr_preview_data", { sessionId: sid }).catch(() => null),
      invokeCmd<{ unstaged: unknown[]; untracked: string[] }>("get_git_status", { sessionId: sid }).catch(() => null),
    ]).then(([preview, status]) => {
      const commits = preview?.commits.length ?? 0;
      const staged = preview?.staged_count ?? 0;
      const unstaged = (status?.unstaged.length ?? 0) + (status?.untracked.length ?? 0);
      if (commits === 0 && staged === 0 && unstaged === 0) {
        s.set(toastsAtom, {
          message: "Ship",
          description: "Nothing to ship — no commits ahead, no staged changes, no unstaged work.",
          type: "info",
        });
        return;
      }
      s.set(triggerShipAtom, { tick: Date.now(), sessionId: sid, inlineMessage: null });
      if (!byAgent) markFeatureUsed("ship-session");
    });
    // Marked above, once the dialog is known to open.
    return false;
  }},
  { id: "rename-branch", label: "Rename Branch", keys: "leader r", category: "action", group: "git", keywords: ["branch", "rename", "git"], handler: () => {
    store().set(renameBranchSignalAtom, (p: number) => p + 1);
  }},
  { id: "clear-completed-tasks", label: "Clear Completed Tasks", keys: "leader t", category: "action", group: "session", keywords: ["tasks", "clear", "done", "completed", "delete"], handler: () => {
    const s = store();
    const done = s.get(activeSessionTasksAtom).filter((t) => t.status === "completed").length;
    if (done === 0) {
      s.set(toastsAtom, { message: "Tasks", description: "No completed tasks to clear", type: "info" });
      return;
    }
    s.set(clearCompletedTasksAtom);
    s.set(toastsAtom, { message: "Tasks", description: `Cleared ${done} completed task${done === 1 ? "" : "s"}`, type: "success" });
  }},
  { id: "complete-merge", label: "Complete Merge", keys: "leader m", category: "action", group: "git", keywords: ["merge", "complete", "finish"], handler: () => {
    const s = store();
    const sid = s.get(activeSessionIdAtom);
    if (!sid) return;
    invokeCmd<boolean>("has_pending_merge", { sessionId: sid })
      .then((pending) => {
        if (!pending) {
          s.set(toastsAtom, { message: "Merge", description: "No pending merge", type: "info" });
          return;
        }
        return invokeCmd<string>("complete_pending_merge", { sessionId: sid })
          .then(() => s.set(toastsAtom, { message: "Merge", description: "Merge commit created", type: "success" }))
          .catch((e: unknown) => {
            // Print full error to console so the user can inspect even if
            // the toast text gets clipped (git stderr is often multi-line).
            console.error("complete_pending_merge failed", e);
            s.set(toastsAtom, {
              message: "Complete merge failed",
              description: `${String(e).slice(0, 220)} — full error in DevTools console.`,
              type: "error",
            });
          });
      });
  }},
  { id: "push-session", label: "Push Session", keys: "leader p", category: "action", group: "git", keywords: ["push", "upload", "remote"], handler: () => {
    const s = store();
    const sid = s.get(activeSessionIdAtom);
    if (!sid) {
      s.set(toastsAtom, { message: "Push", description: "No active session", type: "info" });
      return;
    }
    invokeCmd<boolean>("git_push", { sessionId: sid })
      .then((pushed) => {
        s.set(toastsAtom, {
          message: "Push",
          description: pushed ? "Pushed to remote" : "Nothing to push",
          type: pushed ? "success" : "info",
        });
        s.set(refreshGitInfoAtom, sid);
      })
      .catch((err: unknown) => s.set(toastsAtom, { message: "Push failed", description: String(err), type: "error" }));
  }},
  { id: "command-palette", label: "Command Palette", keys: "ctrl+k", category: "navigation", keywords: ["command", "palette", "search", "find"], handler: () => {} },
  { id: "open-settings", label: "Open Settings", keys: "ctrl+,", category: "navigation", keywords: ["settings", "preferences", "config", "options"], handler: () => {
    const s = store();
    s.set(settingsFocusOnOpenAtom, !agentInitiated);
    s.set(settingsOpenAtom, (prev: boolean) => !prev);
  } },
  { id: "open-getting-started", label: "Open Getting Started", keys: "", category: "navigation", keywords: ["getting", "started", "onboarding", "help", "learn", "tour", "teach"], handler: () => openGettingStarted(!agentInitiated) },
  // Palette-only (keys: "") — StatusBar owns the popover as local state, so
  // these dispatch the same nergal:* CustomEvent pattern as the other
  // registry entries that forward to component-local handlers. One entry per
  // status page (Anthropic / OpenAI) so both are reachable regardless of
  // which agent the active session runs.
  { id: "provider-status-claude", label: "Provider status: Claude", keys: "", category: "navigation", keywords: ["status", "provider", "claude", "anthropic"], handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:open-provider-status", { detail: { provider: "claude" } }));
  }},
  { id: "provider-status-openai", label: "Provider status: OpenAI", keys: "", category: "navigation", keywords: ["status", "provider", "openai", "codex"], handler: () => {
    document.dispatchEvent(new CustomEvent("nergal:open-provider-status", { detail: { provider: "openai" } }));
  }},

  // Last, so an existing override on one of these combos matches first.
  { id: "text-size-increase", label: "Increase Text Size", keys: "ctrl+plus", category: "action", keywords: ["text", "font", "zoom", "bigger"], handler: () => {
    applyTextSize("increase", null, store().get(focusZoneAtom));
  }},
  { id: "text-size-decrease", label: "Decrease Text Size", keys: "ctrl+minus", category: "action", keywords: ["text", "font", "zoom", "smaller"], handler: () => {
    applyTextSize("decrease", null, store().get(focusZoneAtom));
  }},
  { id: "text-size-reset", label: "Reset Text Size", keys: "ctrl+0", category: "action", keywords: ["text", "font", "zoom", "default"], handler: () => {
    applyTextSize("reset", null, store().get(focusZoneAtom));
  }},
]);

/// True while the Settings → Keymap editor is recording a new combo. Global
/// keyboard consumers (the dispatcher, the Settings dialog nav handlers) bail
/// while it's set so the captured keystroke reaches only the recorder.
export const keymapCaptureActiveAtom = atom(false);

/// User keymap overrides (`shortcutId` → keys string) sourced from config.
export const keymapOverridesAtom = atom((get) => get(configAtom).keymap_overrides ?? {});

export { applyKeymapOverrides };

export const resolvedShortcutsAtom = atom<ShortcutAction[]>((get) =>
  applyKeymapOverrides(get(shortcutRegistryAtom), get(keymapOverridesAtom)),
);

provideShortcutHints((actionId) =>
  shortcutHint(actionId, appStore.get(shortcutRegistryAtom), appStore.get(keymapOverridesAtom)),
);
