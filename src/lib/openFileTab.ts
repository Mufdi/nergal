import { showSourceForLineOpen } from "@/lib/markdownPreview";
import { appStore } from "@/stores/jotaiStore";
import { activeTabStateAtom, openTabAction, tabStateMapAtom, type Tab } from "@/stores/rightPanel";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";

export interface ResolvedPath {
  path: string;
  rel: string;
  alias: string;
  line: number | null;
}

export function findFileTab(tabs: Tab[], sessionId: string, resolved: ResolvedPath): Tab | undefined {
  const spellings = [resolved.rel, resolved.path, resolved.alias];
  return tabs.find(
    (t) =>
      t.type === "file" &&
      t.data?.sessionId === sessionId &&
      typeof t.data.path === "string" &&
      spellings.includes(t.data.path),
  );
}

function baseKey(sessionId: string): string | null {
  for (const ws of appStore.get(workspacesAtom)) {
    const session = ws.sessions.find((s) => s.id === sessionId);
    if (session) return session.worktree_path ?? `workspace:${session.workspace_id}`;
  }
  return null;
}

// A relative path means a different file under another base, so it only counts as the same file
// when both sessions resolve to one base; an absolute spelling is unambiguous.
function findDirtyFileTabAnywhere(
  sessionId: string,
  resolved: ResolvedPath,
): { stateKey: string; tab: Tab } | undefined {
  const ownBase = baseKey(sessionId);
  for (const [stateKey, state] of Object.entries(appStore.get(tabStateMapAtom))) {
    for (const tab of state.tabs) {
      if (tab.type !== "file" || !tab.dirty || typeof tab.data?.path !== "string") continue;
      const path = tab.data.path;
      if (path === resolved.path || path === resolved.alias) return { stateKey, tab };
      if (path !== resolved.rel) continue;
      const tabSession = tab.data.sessionId;
      if (tabSession === sessionId) return { stateKey, tab };
      if (typeof tabSession === "string" && ownBase !== null && baseKey(tabSession) === ownBase) {
        return { stateKey, tab };
      }
    }
  }
  return undefined;
}

export function openFileTab(params: { resolved: ResolvedPath; sessionId: string; line: number | null }): void {
  const { resolved, sessionId } = params;
  const line = params.line ?? undefined;
  const dirty = findDirtyFileTabAnywhere(sessionId, resolved);
  if (dirty) {
    if (dirty.stateKey !== appStore.get(activeSessionIdAtom)) {
      appStore.set(tabStateMapAtom, (prev) => ({
        ...prev,
        [dirty.stateKey]: { ...prev[dirty.stateKey], activeTabId: dirty.tab.id },
      }));
      showSourceForLineOpen({ tabId: dirty.tab.id, path: resolved.rel, sessionId: dirty.stateKey }, line);
      appStore.set(activeSessionIdAtom, dirty.stateKey);
      return;
    }
    appStore.set(openTabAction, { tab: { id: dirty.tab.id, type: "file", label: dirty.tab.label, data: dirty.tab.data } });
    showSourceForLineOpen({ tabId: dirty.tab.id, path: resolved.rel }, line);
    return;
  }
  const tabs = appStore.get(activeTabStateAtom).tabs;
  const match = findFileTab(tabs, sessionId, resolved);
  if (match) {
    appStore.set(openTabAction, {
      tab: { id: match.id, type: "file", label: match.label, data: { path: match.data?.path, sessionId, line } },
    });
    showSourceForLineOpen({ tabId: match.id, path: resolved.rel }, line);
    return;
  }
  // Tabs live under the active session while a split pane can belong to another one: a same-id tab
  // of a different session must not be re-activated for this one.
  const plainId = `file:${resolved.rel}`;
  const taken = tabs.some((t) => t.id === plainId);
  const id = taken ? `file:${sessionId}:${resolved.rel}` : plainId;
  const label = resolved.rel.split("/").pop() ?? resolved.rel;
  appStore.set(openTabAction, {
    tab: { id, type: "file", label, data: { path: resolved.rel, sessionId, line } },
  });
}
