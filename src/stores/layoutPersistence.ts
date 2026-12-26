import { atom } from "jotai";
import { hasOpenDialog } from "@/lib/dialogOpen";
import { invoke } from "@/lib/tauri";
import { isShellPane } from "@/lib/paneLayout";
import {
  isStartState,
  planRestore,
  restoredLayout,
  serializeLayout,
  type SavedLayout,
} from "@/lib/layoutPersistence";
import { appStore } from "./jotaiStore";
import { replaceLayoutAction } from "./panes";
import { restoreLaunchQueue } from "./restoreQueue";
import { createRestoreFocusClaim } from "./restoreFocusClaim";
import { focusZoneAtom } from "./shortcuts";
import {
  expandedWorkspaceIdsAtom,
  paneLayoutAtom,
  sessionLaunchModeAtom,
  sessionTabIdsAtom,
  type Workspace,
} from "./workspace";

const SAVE_DEBOUNCE_MS = 500;

export const layoutRestoredAtom = atom(false);

let lastSaved: string | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let inFlight: Promise<void> | null = null;
let restore: Promise<void> | null = null;

let focusSessionHandler: ((sessionId: string) => void) | null = null;
let removeInputListeners: (() => void) | null = null;

const focusClaim = createRestoreFocusClaim({
  setZone: (zone) => appStore.set(focusZoneAtom, zone),
  focusSession: (sessionId) => focusSessionHandler?.(sessionId),
  dialogOpen: hasOpenDialog,
});

function disarmInputListeners() {
  removeInputListeners?.();
  removeInputListeners = null;
}

export function setRestoreFocusHandler(fn: ((sessionId: string) => void) | null) {
  focusSessionHandler = fn;
}

export function restoreFocusTerminalReady(sessionId: string) {
  focusClaim.terminalReady(sessionId);
  if (!focusClaim.isArmed()) disarmInputListeners();
}

function armRestoreFocus(sessionId: string) {
  disarmInputListeners();
  focusClaim.arm(sessionId);
  if (typeof window === "undefined") return;
  const cancel = () => {
    focusClaim.cancel();
    disarmInputListeners();
  };
  window.addEventListener("pointerdown", cancel, true);
  window.addEventListener("keydown", cancel, true);
  removeInputListeners = () => {
    window.removeEventListener("pointerdown", cancel, true);
    window.removeEventListener("keydown", cancel, true);
  };
}

export function resetLayoutPersistenceForTests() {
  focusClaim.cancel();
  disarmInputListeners();
  if (timer !== null) clearTimeout(timer);
  timer = null;
  lastSaved = null;
  inFlight = null;
  restore = null;
}

async function doSave(): Promise<void> {
  // A save before the restore would overwrite the stored layout with the start state.
  if (!appStore.get(layoutRestoredAtom)) return;
  const layout = serializeLayout(appStore.get(paneLayoutAtom), appStore.get(sessionTabIdsAtom));
  const json = JSON.stringify(layout);
  if (json === lastSaved) return;
  try {
    await invoke("save_session_layout", { layout });
    lastSaved = json;
  } catch (err) {
    console.warn("save_session_layout failed", err);
  }
}

function saveNow(): Promise<void> {
  const run = (inFlight ?? Promise.resolve()).then(doSave).catch((err) => {
    console.warn("layout save failed", err);
  });
  inFlight = run;
  void run.then(() => {
    if (inFlight === run) inFlight = null;
  });
  return run;
}

function scheduleSave() {
  if (timer !== null) clearTimeout(timer);
  timer = setTimeout(() => {
    timer = null;
    void saveNow();
  }, SAVE_DEBOUNCE_MS);
}

export function hasPendingLayoutSave(): boolean {
  return timer !== null || inFlight !== null;
}

export async function flushLayoutSave(): Promise<void> {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
  await saveNow();
}

export const restoreSessionLayoutAction = atom(
  null,
  (get, set, args: { saved: SavedLayout | null; workspaces: Workspace[] }): { focusTerminal: boolean } => {
    if (get(layoutRestoredAtom)) return { focusTerminal: false };
    set(layoutRestoredAtom, true);

    const layout = get(paneLayoutAtom);
    const tabs = get(sessionTabIdsAtom);
    if (!isStartState(layout, tabs)) {
      scheduleSave();
      return { focusTerminal: false };
    }

    const plan = planRestore(args.saved, args.workspaces);
    if (plan.panes.length === 0 && plan.tabs.length === 0) return { focusTerminal: false };

    const next = plan.panes.length > 0 ? restoredLayout(plan, layout.nextPaneId, layout.panes.filter(isShellPane)) : null;
    const modes = { ...get(sessionLaunchModeAtom) };
    for (const id of plan.panes) modes[id] = "continue";
    const expanded = new Set(get(expandedWorkspaceIdsAtom) ?? []);
    for (const ws of args.workspaces) {
      if (ws.sessions.some((s) => plan.panes.includes(s.id))) expanded.add(ws.id);
    }

    try {
      set(sessionLaunchModeAtom, modes);
      set(sessionTabIdsAtom, plan.tabs);
      if (next) set(replaceLayoutAction, next);
      restoreLaunchQueue.enqueue(plan.launchOrder);
      set(expandedWorkspaceIdsAtom, expanded);
    } catch (err) {
      for (const id of plan.launchOrder) restoreLaunchQueue.drop(id);
      set(sessionTabIdsAtom, tabs);
      set(replaceLayoutAction, layout);
      console.warn("restoring the session layout failed", err);
      return { focusTerminal: false };
    }
    return { focusTerminal: plan.panes.length > 0 };
  },
);

/// Every call gets the first restore, so a later caller can wait for it to end.
export function restoreLayoutOnce(
  workspaces: Workspace[],
  nextFrame: (cb: () => void) => unknown = requestAnimationFrame,
): Promise<void> {
  restore ??= restoreLayout(workspaces, nextFrame);
  return restore;
}

async function restoreLayout(workspaces: Workspace[], nextFrame: (cb: () => void) => unknown): Promise<void> {
  let saved: SavedLayout | null = null;
  try {
    saved = await invoke<SavedLayout | null>("get_session_layout");
  } catch {
    saved = null;
  }
  try {
    const { focusTerminal } = appStore.set(restoreSessionLayoutAction, { saved, workspaces });
    // Workspace's mount effect hands the zone to the sidebar in an animation frame; set it after that.
    if (focusTerminal) {
      const { panes, focusedIndex } = appStore.get(paneLayoutAtom);
      const focusedSession = panes[focusedIndex]?.sessionId;
      if (focusedSession) armRestoreFocus(focusedSession);
      nextFrame(() => {
        if (!hasOpenDialog()) appStore.set(focusZoneAtom, "terminal");
      });
    }
  } catch (err) {
    console.warn("restoring the session layout failed", err);
  }
}

export function startLayoutPersistence(store = appStore): () => void {
  const onChange = () => {
    if (store.get(layoutRestoredAtom)) scheduleSave();
  };
  const unsubLayout = store.sub(paneLayoutAtom, () => {
    const inPane = new Set(store.get(paneLayoutAtom).panes.map((p) => p.sessionId));
    for (const id of restoreLaunchQueue.queued()) {
      if (!inPane.has(id)) restoreLaunchQueue.drop(id);
    }
    onChange();
  });
  const unsubTabs = store.sub(sessionTabIdsAtom, onChange);
  return () => {
    unsubLayout();
    unsubTabs();
  };
}
