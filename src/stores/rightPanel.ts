import { atom, type Getter, type Setter } from "jotai";
import { activeSessionIdAtom } from "./workspace";
import { closedTabsStackAtom, CLOSED_TABS_MAX, isAgentInitiated } from "./shortcuts";
import { pushBounded } from "@/lib/boundedRecord";
import { sessionScopedMapAtom } from "./sessionScope";
import { NO_SESSION_PANEL_KEY } from "./panelCollapse";
// Safe cycle with pinnedNotes.ts: both sides only touch the imported atoms inside callbacks.
import { pinnedNotesMapAtom } from "./pinnedNotes";
import { toastsAtom } from "./toast";
import { discardFile, hasUnsavedFile, saveFile } from "./fileAutosave";
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";

export type TabType = "plan" | "diff" | "spec" | "git" | "transcript" | "file" | "browser" | "obsidiannote" | "clickup" | "clickup-task" | "linear" | "linear-issue" | "linear-vault-issue" | "crosssession" | "agentactivity" | "artifacts";

export type PanelCategory = "document" | "tool";

/// Display label for a standalone view panel (and its virtual tab in the
/// TabBar). Single source for RightPanel's header + the TabBar virtual tab.
export function viewPanelLabel(view: TabType): string {
  const labels: Record<TabType, string> = {
    plan: "Plans",
    file: "Files",
    diff: "Diff",
    spec: "Spec",
    git: "Git",
    transcript: "Transcript",
    browser: "Browser",
    obsidiannote: "Obsidian",
    clickup: "ClickUp",
    "clickup-task": "Task",
    linear: "Linear",
    "linear-issue": "Issue",
    "linear-vault-issue": "Issue",
    crosssession: "Cross-session",
    agentactivity: "Agent activity",
    artifacts: "Artifacts",
  };
  return labels[view];
}

export const PANEL_CATEGORY_MAP: Record<TabType, PanelCategory> = {
  plan: "document",
  spec: "document",
  transcript: "document",
  file: "document",
  git: "tool",
  diff: "tool",
  browser: "tool",
  obsidiannote: "document",
  clickup: "tool",
  // A single task opened as a tab — content document, not a launcher/tool view.
  "clickup-task": "document",
  linear: "tool",
  // A single issue opened as a tab — document, mirrors clickup-task.
  "linear-issue": "document",
  "linear-vault-issue": "document",
  crosssession: "tool",
  agentactivity: "tool",
  artifacts: "tool",
};

export interface Tab {
  id: string;
  type: TabType;
  label: string;
  pinned: boolean;
  dirty: boolean;
  category: PanelCategory;
  data?: Record<string, unknown>;
}

export interface TabState {
  tabs: Tab[];
  activeTabId: string | null;
  previewTabId: string | null;
}

const SINGLETON_TYPES: TabType[] = ["git", "browser", "clickup", "linear", "crosssession", "agentactivity", "artifacts"];
const defaultTabState: TabState = { tabs: [], activeTabId: null, previewTabId: null };

export const expandRightPanelAtom = atom(0);
export const tabOpenedSignalAtom = atom(0);

/// Whether the right panel's file-picker overlay (Ctrl+Shift+K) is open. Lifted
/// out of RightPanel local state so DiffView can bail its capture-phase chunk
/// listener while the picker owns arrow keys — without this, DiffView's
/// `j`/`k`/arrow handler stops the picker from receiving keys (capture wins
/// over React's onKeyDown bubble).
export const filePickerOpenAtom = atom(false);

/// Per-session standalone panel view (e.g. Git panel opened via Ctrl+Shift+G
/// without a tab). Keyed by sessionId so each session remembers what it was
/// showing — switching sessions and back restores the panel without needing
/// a tab to anchor it. Tabs already persist via `tabStateMapAtom`; this is
/// the equivalent for tab-less standalone panels.
export const activePanelViewMapAtom = sessionScopedMapAtom<TabType | null>();

export { rightPanelCollapsedMapAtom, NO_SESSION_PANEL_KEY } from "./panelCollapse";

/// Reader/writer facade keyed by the active session. All call sites use
/// `useAtomValue` / `useSetAtom`, so flipping this from primitive to derived
/// is transparent — they keep working without touching their code.
export const activePanelViewAtom = atom<TabType | null, [TabType | null], void>(
  (get) => {
    const key = get(activeSessionIdAtom) ?? NO_SESSION_PANEL_KEY;
    return get(activePanelViewMapAtom)[key] ?? null;
  },
  (get, set, view: TabType | null) => {
    const key = get(activeSessionIdAtom) ?? NO_SESSION_PANEL_KEY;
    set(activePanelViewMapAtom, (prev) => ({ ...prev, [key]: view }));
  },
);

export const tabStateMapAtom = sessionScopedMapAtom<TabState>();

export const activeTabStateAtom = atom<TabState>((get) => {
  const id = get(activeSessionIdAtom);
  if (!id) return defaultTabState;
  return get(tabStateMapAtom)[id] ?? defaultTabState;
});

export const activeTabsAtom = atom<Tab[]>((get) => {
  return get(activeTabStateAtom).tabs;
});

export const activeTabAtom = atom<Tab | null>((get) => {
  const state = get(activeTabStateAtom);
  if (!state.activeTabId) return null;
  const tab = state.tabs.find((t) => t.id === state.activeTabId) ?? null;
  if (tab && !tab.category) {
    return { ...tab, category: PANEL_CATEGORY_MAP[tab.type] };
  }
  return tab;
});

export const activeTabIdAtom = atom(
  (get) => get(activeTabStateAtom).activeTabId,
  (get, set, tabId: string | null) => {
    const sessionId = get(activeSessionIdAtom);
    if (!sessionId) return;
    set(tabStateMapAtom, (prev) => {
      const state = prev[sessionId] ?? defaultTabState;
      return { ...prev, [sessionId]: { ...state, activeTabId: tabId } };
    });
  },
);

export const openTabAction = atom(
  null,
  (get, set, params: { tab: Omit<Tab, "pinned" | "dirty" | "category"> & { dirty?: boolean }; isPinned?: boolean; activate?: boolean }) => {
    const sessionId = get(activeSessionIdAtom);
    if (!sessionId) return;

    const { tab: partial } = params;
    const activate = params.activate ?? true;

    // activate:false restores are background ops (pinned-note tabs on a
    // session switch) — the signal would focus the panel.
    if (activate) set(tabOpenedSignalAtom, (n) => n + 1);
    set(tabStateMapAtom, (prev) => {
      const state = prev[sessionId] ?? defaultTabState;
      const isSingleton = SINGLETON_TYPES.includes(partial.type);
      const focused = (id: string) => (activate ? id : state.activeTabId);

      if (isSingleton) {
        const existing = state.tabs.find((t) => t.type === partial.type);
        if (existing) {
          return { ...prev, [sessionId]: { ...state, activeTabId: focused(existing.id) } };
        }
      }

      const existingById = state.tabs.find((t) => t.id === partial.id);
      if (existingById) {
        const nextLine = partial.data?.line;
        if (partial.type === "file" && typeof nextLine === "number" && !existingById.dirty) {
          // Only `line`: a different `sessionId` makes the autosave store drop the text it holds for this tab.
          const tabs = state.tabs.map((t) =>
            t.id === existingById.id ? { ...t, data: { ...t.data, line: nextLine } } : t,
          );
          return { ...prev, [sessionId]: { ...state, tabs, activeTabId: focused(existingById.id) } };
        }
        return { ...prev, [sessionId]: { ...state, activeTabId: focused(existingById.id) } };
      }

      const newTab: Tab = {
        id: partial.id,
        type: partial.type,
        label: partial.label,
        pinned: true,
        dirty: partial.dirty ?? false,
        category: PANEL_CATEGORY_MAP[partial.type],
        data: partial.data,
      };

      const tabs = [...state.tabs, newTab];
      return { ...prev, [sessionId]: { ...state, tabs, activeTabId: focused(newTab.id) } };
    });
  },
);

export type DiscardOutcome = "closed" | "tab_dirty" | "tab_pinned" | "no_tab";

function closeTab(
  get: Getter,
  set: Setter,
  tabId: string | undefined,
  discard: boolean,
  sessionId = get(activeSessionIdAtom),
): DiscardOutcome {
  if (!sessionId) return "no_tab";
  const state = get(tabStateMapAtom)[sessionId] ?? defaultTabState;
  const id = tabId ?? state.activeTabId;
  const tab = state.tabs.find((t) => t.id === id);
  if (!tab) return "no_tab";

  // Closing a context-pinned note would silently desync the pin from the
  // agent's context — require an explicit unpin first.
  if (tab.type === "obsidiannote" && (get(pinnedNotesMapAtom)[sessionId] ?? []).includes(tab.data?.path as string)) {
    return "tab_pinned";
  }
  if (tab.dirty && !discard) return "tab_dirty";

  const index = state.tabs.findIndex((t) => t.id === tab.id);
  const next = state.tabs.filter((t) => t.id !== tab.id);
  if (tab.dirty) discardFile(sessionId, tab.id);
  set(closedTabsStackAtom, (stack) => pushBounded(stack, { ...tab, dirty: false }, CLOSED_TABS_MAX));
  const activeTabId =
    state.activeTabId === tab.id ? (next[Math.min(index, next.length - 1)]?.id ?? null) : state.activeTabId;
  const previewTabId = state.previewTabId === tab.id ? null : state.previewTabId;
  set(tabStateMapAtom, (prev) => ({ ...prev, [sessionId]: { tabs: next, activeTabId, previewTabId } }));
  return "closed";
}

// One dialog at a time: a repeated close request must not queue another one.
let askingDiscard = false;
// A save that hangs delays the question, and every request made meanwhile would ask it again.
const closingFileTabs = new Set<string>();

async function closeFileTab(get: Getter, set: Setter, sessionId: string, tabId: string): Promise<void> {
  const closing = JSON.stringify([sessionId, tabId]);
  if (closingFileTabs.has(closing)) return;
  closingFileTabs.add(closing);
  await saveFile(sessionId, tabId);
  closingFileTabs.delete(closing);
  if (!hasUnsavedFile(sessionId, tabId)) {
    closeTab(get, set, tabId, false, sessionId);
    return;
  }
  if (askingDiscard || !get(tabStateMapAtom)[sessionId]?.tabs.some((t) => t.id === tabId)) return;
  askingDiscard = true;
  const label = get(tabStateMapAtom)[sessionId]?.tabs.find((t) => t.id === tabId)?.label ?? "";
  const discard = await confirm({
    title: "Discard unsaved changes?",
    body: escapeHtml(label),
    // The question can arrive seconds after the request, while the user is still typing.
    enterConfirms: false,
    confirmLabel: "Discard",
    cancelLabel: "Cancel",
    kind: "warning",
    destructive: true,
  });
  askingDiscard = false;
  if (discard) closeTab(get, set, tabId, true, sessionId);
}

export const closeTabAction = atom(null, (get, set, tabId: string) => {
  const sessionId = get(activeSessionIdAtom);
  if (!isAgentInitiated() && sessionId && hasUnsavedFile(sessionId, tabId)) {
    void closeFileTab(get, set, sessionId, tabId);
    return;
  }
  if (closeTab(get, set, tabId, false) === "tab_pinned") {
    set(toastsAtom, {
      message: "Note is pinned to the session",
      description: "Unpin it first to close the tab.",
      type: "info",
    });
  }
});

export const discardTabAction = atom(
  null,
  (get, set, params: { tabId?: string; discard: boolean }): DiscardOutcome =>
    closeTab(get, set, params.tabId, params.discard),
);

export const pinTabAction = atom(null, (get, set, tabId: string) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) return;

  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    const tabs = state.tabs.map((t) => (t.id === tabId ? { ...t, pinned: true } : t));
    const previewTabId = state.previewTabId === tabId ? null : state.previewTabId;
    return { ...prev, [sessionId]: { ...state, tabs, previewTabId } };
  });
});

export const reorderTabsAction = atom(null, (get, set, params: { sourceId: string; targetId: string; side: "left" | "right" }) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) return;

  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    const source = state.tabs.find((t) => t.id === params.sourceId);
    if (!source) return prev;
    const filtered = state.tabs.filter((t) => t.id !== params.sourceId);
    const targetIdx = filtered.findIndex((t) => t.id === params.targetId);
    if (targetIdx === -1) return prev;
    const insertIdx = params.side === "right" ? targetIdx + 1 : targetIdx;
    filtered.splice(insertIdx, 0, source);
    return { ...prev, [sessionId]: { ...state, tabs: filtered } };
  });
});

export const setDirtyAction = atom(null, (get, set, params: { tabId: string; dirty: boolean; sessionId?: string | null }) => {
  const sessionId = params.sessionId ?? get(activeSessionIdAtom);
  if (!sessionId) return;

  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    const tabs = state.tabs.map((t) => (t.id === params.tabId ? { ...t, dirty: params.dirty } : t));
    return { ...prev, [sessionId]: { ...state, tabs } };
  });
});

/// Replace the `path` field on a tab's `data` blob so a viewer can swap which
/// file it shows without remounting via close+open. Used by DiffView's file
/// prev/next chevrons (and Ctrl+Left/Right) to navigate within
/// `activeSessionFilesAtom` while keeping the tab — and its diff state —
/// in place.
export const setTabPathAction = atom(null, (get, set, params: { tabId: string; path: string }) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) return;
  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    const tabs = state.tabs.map((t) =>
      t.id === params.tabId
        ? { ...t, data: { ...(t.data ?? {}), path: params.path, editing: undefined } }
        : t,
    );
    return { ...prev, [sessionId]: { ...state, tabs } };
  });
});

/// `editing` is the key of the document whose editor the tab shows, `null` for the reading view.
export const setTabEditingAction = atom(null, (get, set, params: { tabId: string; editing: string | null }) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) return;
  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    const tabs = state.tabs.map((t) =>
      t.id === params.tabId ? { ...t, data: { ...t.data, editing: params.editing ?? undefined } } : t,
    );
    return { ...prev, [sessionId]: { ...state, tabs } };
  });
});

export const setTabSubTabAction = atom(null, (get, set, params: { tabId: string; subTab: string; sessionId?: string }) => {
  const sessionId = params.sessionId ?? get(activeSessionIdAtom);
  if (!sessionId) return;
  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    const tabs = state.tabs.map((t) =>
      t.id === params.tabId ? { ...t, data: { ...t.data, subTab: params.subTab } } : t,
    );
    return { ...prev, [sessionId]: { ...state, tabs } };
  });
});

/// Skips stack entries whose tab is already open in the session, so a second
/// reopen never duplicates a tab.
export const reopenTabAction = atom(null, (get, set): Tab | null => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) return null;

  const stack = get(closedTabsStackAtom);
  const open = new Set((get(tabStateMapAtom)[sessionId] ?? defaultTabState).tabs.map((t) => t.id));
  let at = stack.length - 1;
  while (at >= 0 && open.has(stack[at].id)) at -= 1;
  if (at < 0) return null;

  const closed = stack[at];
  const { editing, ...data } = closed.data ?? {};
  const { subTab, ...fileData } = data;
  const tab = { ...closed, data: closed.type === "file" ? fileData : closed.data && data, dirty: false };
  set(closedTabsStackAtom, stack.filter((_, i) => i !== at));
  set(tabStateMapAtom, (prev) => {
    const state = prev[sessionId] ?? defaultTabState;
    return { ...prev, [sessionId]: { tabs: [...state.tabs, tab], activeTabId: tab.id, previewTabId: state.previewTabId } };
  });
  return tab;
});

/// Tracks the current spec artifact being viewed (changeName + artifactPath).
/// Updated by SpecPanel, read by TopBar for "Open in IDE".
export const currentSpecArtifactAtom = atom<{ changeName: string; artifactPath: string } | null>(null);

interface FileBrowserState {
  rootEntries: { name: string; is_dir: boolean; path: string }[];
  expanded: string[];
  children: Record<string, { name: string; is_dir: boolean; path: string }[]>;
  lastOpened: string | null;
}

/// Module-level so reopening the file picker (or its mount-unmount cycle as
/// the overlay opens/closes) doesn't drop expanded dirs, cached listings, or
/// the last-opened file. Keyed per session.
export const fileBrowserStateMapAtom = sessionScopedMapAtom<FileBrowserState>();

/// Persists the active sub-tab (pill) per spec change across tab switches.
/// Keyed by changeName, NOT sessionId — a spec change is shared across
/// sessions, so this stays a plain atom (out of the session-prune registry).
export const specSubTabMapAtom = atom<Record<string, string>>({});


/// Returns the category of the currently active panel/tab, or null if no panel is open.
/// Used by the layout preset engine to determine target proportions.
export const activePanelCategoryAtom = atom<PanelCategory | null>((get) => {
  const activeTab = get(activeTabAtom);
  if (activeTab) return activeTab.category;
  const panelView = get(activePanelViewAtom);
  if (panelView) return PANEL_CATEGORY_MAP[panelView];
  return null;
});
