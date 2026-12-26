import { appStore } from "@/stores/jotaiStore";
import {
  commandPaletteOpenAtom,
  focusZoneAtom,
  openPanel,
  paletteArmedAtom,
  setTerminalFullscreen,
  shortcutRegistryAtom,
} from "@/stores/shortcuts";
import { requestPanel, type PanelName, type PanelRequest } from "@/components/layout/panelRequests";
import { rightCollapsedAtom, sidebarCollapsedAtom, terminalFullscreenAtom } from "@/stores/layout";
import { settingsFocusOnOpenAtom, settingsOpenAtom, settingsSectionRequestAtom } from "@/stores/config";
import {
  activePanelViewAtom,
  activeTabAtom,
  activeTabIdAtom,
  activeTabsAtom,
  discardTabAction,
  openTabAction,
  reopenTabAction,
  type TabType,
} from "@/stores/rightPanel";
import { closedTabsStackAtom } from "@/stores/shortcuts";
import {
  closePaneAction,
  closeShellPaneAction,
  focusPaneAction,
  replaceLayoutAction,
} from "@/stores/panes";
import {
  addAdHocShell,
  activeQuakeShellAtom,
  quakeOpenMapAtom,
  quakeShellsAtom,
  removeShell,
} from "@/stores/quake";
import { closeZenModeAtom, prZenAtom, zenModeAtom } from "@/stores/zenMode";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { browserSessionsAtom, browserToggleModeAction } from "@/stores/browser";
import { activeSessionIdAtom, paneLayoutAtom, sessionTabIdsAtom, workspacesAtom } from "@/stores/workspace";
import {
  isShellPane,
  neighborPaneIndex,
  nextTabForPane,
  openPaneBeside,
  openShellPaneBeside,
  paneIndexOf,
  sessionPaneCount,
} from "@/lib/paneLayout";
import { openFileTab } from "@/lib/openFileTab";
import { refuse } from "./refuse";
import type { CtlHandlers } from "./runRequest";

const PANEL_VIEWS: readonly TabType[] = [
  "plan",
  "file",
  "diff",
  "spec",
  "git",
  "browser",
  "obsidiannote",
  "linear",
  "crosssession",
];

const MIRROR_WAIT_MS = 500;
const ZEN_WAIT_MS = 500;

function activeSession(): string {
  const id = appStore.get(activeSessionIdAtom);
  if (!id) throw refuse("not_available", "no active session");
  return id;
}

async function paneCapacity(): Promise<number> {
  const { measurePaneCapacity } = await import("@/components/terminal/paneRoom");
  return measurePaneCapacity();
}

function waitUntil(check: () => boolean, ms: number): Promise<boolean> {
  if (check()) return Promise.resolve(true);
  return new Promise((resolve) => {
    const poll = setInterval(() => {
      if (!check()) return;
      clearInterval(poll);
      clearTimeout(timeout);
      resolve(true);
    }, 20);
    const timeout = setTimeout(() => {
      clearInterval(poll);
      resolve(false);
    }, ms);
  });
}

function boolArg(args: Record<string, unknown>, key: string): boolean {
  if (typeof args[key] !== "boolean") throw refuse("invalid_args", `${key} must be a boolean`);
  return args[key];
}

function sessionCwd(sessionId: string): string | null {
  for (const ws of appStore.get(workspacesAtom)) {
    const session = ws.sessions.find((s) => s.id === sessionId);
    if (session) return session.worktree_path ?? ws.repo_path;
  }
  return null;
}

function joinPath(base: string, relative: string): string {
  const parts: string[] = [];
  for (const part of `${base}/${relative}`.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") parts.pop();
    else parts.push(part);
  }
  return `/${parts.join("/")}`;
}

function zenOpen(): boolean {
  const sessionId = appStore.get(activeSessionIdAtom);
  const browserFloating = sessionId !== null && appStore.get(browserSessionsAtom)[sessionId]?.mode === "floating";
  return (
    appStore.get(zenModeAtom).open ||
    appStore.get(conflictsZenOpenAtom) ||
    appStore.get(prZenAtom) !== null ||
    browserFloating
  );
}

function layoutGet(): unknown {
  const sessionId = appStore.get(activeSessionIdAtom);
  const layout = appStore.get(paneLayoutAtom);
  const tab = appStore.get(activeTabAtom);
  const shells = sessionId ? (appStore.get(quakeShellsAtom)[sessionId] ?? []) : [];
  return {
    active_session_id: sessionId,
    session_tabs: appStore.get(sessionTabIdsAtom),
    panes: layout.panes.map((pane, index) => ({
      index,
      kind: isShellPane(pane) ? "shell" : "session",
      id: isShellPane(pane) ? pane.shellId : pane.sessionId,
      focused: index === layout.focusedIndex,
    })),
    focus_zone: appStore.get(focusZoneAtom),
    sidebar: { collapsed: appStore.get(sidebarCollapsedAtom) },
    right_panel: {
      view: appStore.get(activePanelViewAtom),
      collapsed: appStore.get(rightCollapsedAtom),
      active_tab_id: tab?.id ?? null,
    },
    quake: {
      open: sessionId ? (appStore.get(quakeOpenMapAtom)[sessionId] ?? false) : false,
      shells: shells.map((shell) => ({ id: shell.shellId, label: shell.label })),
      active: sessionId ? (appStore.get(activeQuakeShellAtom)[sessionId] ?? null) : null,
    },
    zen_open: zenOpen(),
    fullscreen: appStore.get(terminalFullscreenAtom),
  };
}

async function applyCollapsed(
  name: PanelName,
  raw: unknown,
  mirror: typeof sidebarCollapsedAtom,
): Promise<boolean> {
  if (raw !== "open" && raw !== "collapsed") throw refuse("invalid_args", `${name} must be "open" or "collapsed"`);
  const request: PanelRequest = raw;
  requestPanel(name, request);
  return waitUntil(() => appStore.get(mirror) === (request === "collapsed"), MIRROR_WAIT_MS);
}

async function layoutSet(args: Record<string, unknown>): Promise<unknown> {
  let applied = true;
  if (args.sidebar !== undefined) {
    applied = (await applyCollapsed("sidebar", args.sidebar, sidebarCollapsedAtom)) && applied;
  }
  if (args.right_panel !== undefined) {
    applied = (await applyCollapsed("right", args.right_panel, rightCollapsedAtom)) && applied;
  }
  if (args.fullscreen !== undefined) setTerminalFullscreen(boolArg(args, "fullscreen"));
  return {
    applied,
    sidebar: { collapsed: appStore.get(sidebarCollapsedAtom) },
    right_panel: { collapsed: appStore.get(rightCollapsedAtom) },
    fullscreen: appStore.get(terminalFullscreenAtom),
  };
}

async function paneSplit(args: Record<string, unknown>): Promise<unknown> {
  // Before the layout: a pane added during the wait would be dropped, and its shell killed.
  const capacity = await paneCapacity();
  const tabs = appStore.get(sessionTabIdsAtom);
  const layout = appStore.get(paneLayoutAtom);
  const target = typeof args.session_id === "string" ? args.session_id : nextTabForPane(tabs, layout);
  if (!target || !tabs.includes(target)) throw refuse("not_open", "that session has no open tab to show in a pane");
  const next = openPaneBeside(layout, target, capacity);
  if (next.result === "no-room") throw refuse("no_room", "the window has no room for another pane");
  appStore.set(replaceLayoutAction, next.layout);
  return { session_id: target, result: next.result };
}

function paneClose(args: Record<string, unknown>): unknown {
  const layout = appStore.get(paneLayoutAtom);
  const index = typeof args.index === "number" ? args.index : layout.focusedIndex;
  const pane = layout.panes[index];
  if (!pane) throw refuse("no_such_pane", `no pane at index ${index}`);
  if (isShellPane(pane)) throw refuse("shell_pane", "that is a shell pane; use pane.close-shell");
  if (sessionPaneCount(layout) <= 1) throw refuse("last_pane", "the last session pane cannot be closed");
  appStore.set(closePaneAction, index);
  return { index, closed: true };
}

function paneCloseShell(args: Record<string, unknown>): unknown {
  const shellId = String(args.shell_id);
  const pane = appStore.get(paneLayoutAtom).panes.find((p) => p.shellId === shellId);
  if (!pane) throw refuse("no_such_pane", `no shell pane ${shellId}`);
  appStore.set(closeShellPaneAction, shellId);
  return { shell_id: shellId, closed: true };
}

function paneFocus(args: Record<string, unknown>): unknown {
  const layout = appStore.get(paneLayoutAtom);
  let index = -1;
  if (typeof args.index === "number") {
    index = args.index;
  } else if (args.direction === "left" || args.direction === "right") {
    index = neighborPaneIndex(layout, args.direction === "left" ? -1 : 1) ?? -1;
  } else if (typeof args.session_id === "string") {
    index = paneIndexOf(layout, args.session_id);
  } else {
    throw refuse("invalid_args", "pass one of index, direction or session_id");
  }
  if (index < 0 || index >= layout.panes.length) throw refuse("no_such_pane", "no pane matches that target");
  appStore.set(focusPaneAction, index);
  return { index };
}

async function paneOpenShell(): Promise<unknown> {
  const capacity = await paneCapacity();
  const shellId = crypto.randomUUID();
  const next = openShellPaneBeside(appStore.get(paneLayoutAtom), shellId, capacity);
  if (next.result === "no-room") throw refuse("no_room", "the window has no room for another pane");
  appStore.set(replaceLayoutAction, next.layout);
  return { shell_id: shellId };
}

function panelOpen(args: Record<string, unknown>): unknown {
  const view = args.view as TabType;
  if (!PANEL_VIEWS.includes(view)) throw refuse("unknown_view", `${String(args.view)} is not an agent-facing view`);
  openPanel(view, { focus: false });
  return { view };
}

function panelClose(): unknown {
  const view = appStore.get(activePanelViewAtom);
  if (view !== null) appStore.set(activePanelViewAtom, null);
  return { closed: view !== null, view };
}

function tabList(): unknown {
  const activeId = appStore.get(activeTabIdAtom);
  return {
    tabs: appStore.get(activeTabsAtom).map((tab) => ({
      id: tab.id,
      type: tab.type,
      label: tab.label,
      pinned: tab.pinned,
      dirty: tab.dirty,
      active: tab.id === activeId,
    })),
    reopenable: appStore.get(closedTabsStackAtom).length,
  };
}

function tabOpen(args: Record<string, unknown>): unknown {
  const sessionId = appStore.get(activeSessionIdAtom);
  if (!sessionId) throw refuse("not_available", "no active session");
  const type = args.type;
  if (type === "transcript") {
    const target = String(args.session_id);
    appStore.set(openTabAction, {
      tab: { id: `transcript-${target}`, type: "transcript", label: "Transcript", data: { sessionId: target } },
      isPinned: true,
    });
    return { tab_id: appStore.get(activeTabIdAtom) };
  }
  if (type !== "file" && type !== "diff") throw refuse("invalid_args", `unsupported tab type ${String(type)}`);
  const raw = String(args.path);
  const base = sessionCwd(typeof args.session_id === "string" ? args.session_id : sessionId);
  const path = raw.startsWith("/") ? joinPath("/", raw) : joinPath(base ?? "/", raw);
  if (type === "file") {
    openFileTab({ resolved: { path, rel: path, alias: path, line: null }, sessionId, line: null });
  } else {
    appStore.set(openTabAction, {
      tab: { id: `diff-${path}`, type: "diff", label: path.split("/").pop() ?? path, data: { path, sessionId } },
    });
  }
  return { tab_id: appStore.get(activeTabIdAtom) };
}

function tabClose(args: Record<string, unknown>): unknown {
  const tabId = typeof args.tab_id === "string" ? args.tab_id : undefined;
  const outcome = appStore.set(discardTabAction, { tabId, discard: args.discard === true });
  if (outcome !== "closed") throw refuse(outcome === "no_tab" ? "no_such_tab" : outcome, `tab not closed: ${outcome}`);
  return { closed: true, tab_id: tabId ?? null };
}

function tabReopen(): unknown {
  const tab = appStore.set(reopenTabAction);
  if (!tab) throw refuse("nothing_to_reopen", "no closed tab to reopen");
  return { tab_id: tab.id };
}

function tabFocus(args: Record<string, unknown>): unknown {
  const tabs = appStore.get(activeTabsAtom);
  let target: string | undefined;
  if (typeof args.tab_id === "string") {
    target = tabs.find((t) => t.id === args.tab_id)?.id;
  } else if (args.direction === "next" || args.direction === "prev") {
    const current = tabs.findIndex((t) => t.id === appStore.get(activeTabIdAtom));
    const step = args.direction === "next" ? 1 : -1;
    const next = current < 0 ? (step === 1 ? 0 : tabs.length - 1) : (current + step + tabs.length) % tabs.length;
    target = tabs[next]?.id;
  } else {
    throw refuse("invalid_args", "pass tab_id or direction");
  }
  if (!target) throw refuse("no_such_tab", "no tab matches that target");
  appStore.set(activeTabIdAtom, target);
  return { tab_id: target };
}

function focusNote(surface: "palette" | "quake"): { note: string } {
  return { note: `Keyboard focus did not move; the user takes it with a click or the ${surface} shortcut.` };
}

function quakeSet(args: Record<string, unknown>): unknown {
  const sessionId = activeSession();
  const open = boolArg(args, "open");
  if (open && (appStore.get(quakeShellsAtom)[sessionId] ?? []).length === 0) addAdHocShell(sessionId);
  const opening = open && !appStore.get(quakeOpenMapAtom)[sessionId];
  appStore.set(quakeOpenMapAtom, (prev) => ({ ...prev, [sessionId]: open }));
  const shells = (appStore.get(quakeShellsAtom)[sessionId] ?? []).map((s) => s.shellId);
  return { open, shells, ...(opening && focusNote("quake")) };
}

function quakeShellNew(): unknown {
  const sessionId = activeSession();
  addAdHocShell(sessionId);
  return { shell_id: appStore.get(activeQuakeShellAtom)[sessionId] ?? null };
}

function quakeShellFocus(args: Record<string, unknown>): unknown {
  const sessionId = activeSession();
  const shells = appStore.get(quakeShellsAtom)[sessionId] ?? [];
  let target: string | undefined;
  if (typeof args.shell_id === "string") {
    target = shells.find((s) => s.shellId === args.shell_id)?.shellId;
  } else if (args.direction === "next" || args.direction === "prev") {
    const activeId = appStore.get(activeQuakeShellAtom)[sessionId] ?? shells[0]?.shellId;
    const current = shells.findIndex((s) => s.shellId === activeId);
    const step = args.direction === "next" ? 1 : -1;
    target = shells.length === 0 ? undefined : shells[(Math.max(current, 0) + step + shells.length) % shells.length].shellId;
  } else {
    throw refuse("invalid_args", "pass shell_id or direction");
  }
  if (!target) throw refuse("no_such_shell", "no quake shell matches that target");
  appStore.set(activeQuakeShellAtom, (prev) => ({ ...prev, [sessionId]: target }));
  return { shell_id: target };
}

function quakeShellClose(args: Record<string, unknown>): unknown {
  const sessionId = activeSession();
  const shells = appStore.get(quakeShellsAtom)[sessionId] ?? [];
  const target =
    typeof args.shell_id === "string" ? args.shell_id : (appStore.get(activeQuakeShellAtom)[sessionId] ?? shells[0]?.shellId);
  if (!target || !shells.some((s) => s.shellId === target)) throw refuse("no_such_shell", "no quake shell matches that target");
  removeShell(sessionId, target, true);
  return { shell_id: target, closed: true };
}

function zenTargetAvailable(): boolean {
  const tab = appStore.get(activeTabAtom);
  const type = tab?.type ?? appStore.get(activePanelViewAtom);
  if (type === "browser" || type === "git") return true;
  if (type === "diff" || type === "file") return typeof tab?.data?.path === "string";
  return false;
}

async function zenSet(args: Record<string, unknown>): Promise<unknown> {
  const open = boolArg(args, "open");
  if (!open) {
    appStore.set(closeZenModeAtom);
    appStore.set(conflictsZenOpenAtom, false);
    const sessionId = appStore.get(activeSessionIdAtom);
    if (sessionId && appStore.get(browserSessionsAtom)[sessionId]?.mode === "floating") {
      appStore.set(browserToggleModeAction, sessionId);
    }
    return { open: false };
  }
  if (zenOpen()) return { open: true };
  if (!zenTargetAvailable()) throw refuse("not_available", "the active panel has no Zen target");
  appStore.get(shortcutRegistryAtom).find((a) => a.id === "expand-zen")?.handler();
  if (!(await waitUntil(zenOpen, ZEN_WAIT_MS))) throw refuse("not_available", "the active panel has no Zen target");
  return { open: true };
}

function settingsOpen(args: Record<string, unknown>): unknown {
  if (typeof args.section === "string") appStore.set(settingsSectionRequestAtom, args.section);
  if (!appStore.get(settingsOpenAtom)) appStore.set(settingsFocusOnOpenAtom, false);
  appStore.set(settingsOpenAtom, true);
  return { open: true };
}

export const layoutHandlers: CtlHandlers = {
  "layout.get": layoutGet,
  "layout.set": layoutSet,
  "pane.split": paneSplit,
  "pane.close": paneClose,
  "pane.close-shell": paneCloseShell,
  "pane.focus": paneFocus,
  "pane.open-shell": paneOpenShell,
  "panel.open": panelOpen,
  "panel.close": panelClose,
  "tab.list": tabList,
  "tab.open": tabOpen,
  "tab.close": tabClose,
  "tab.reopen": tabReopen,
  "tab.focus": tabFocus,
  "quake.set": quakeSet,
  "quake.shell-new": quakeShellNew,
  "quake.shell-focus": quakeShellFocus,
  "quake.shell-close": quakeShellClose,
  "zen.set": zenSet,
  "settings.open": settingsOpen,
  "settings.close": () => {
    appStore.set(settingsOpenAtom, false);
    return { open: false };
  },
  "palette.set": (args) => {
    const open = boolArg(args, "open");
    const opening = open && !appStore.get(commandPaletteOpenAtom);
    if (!open || opening) appStore.set(paletteArmedAtom, !open);
    appStore.set(commandPaletteOpenAtom, open);
    return { open, ...(opening && focusNote("palette")) };
  },
};
