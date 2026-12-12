import { appStore } from "@/stores/jotaiStore";
import { activeTabStateAtom, openTabAction, type Tab } from "@/stores/rightPanel";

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

export function openFileTab(params: { resolved: ResolvedPath; sessionId: string; line: number | null }): void {
  const { resolved, sessionId } = params;
  const line = params.line ?? undefined;
  const tabs = appStore.get(activeTabStateAtom).tabs;
  const match = findFileTab(tabs, sessionId, resolved);
  if (match) {
    appStore.set(openTabAction, {
      tab: { id: match.id, type: "file", label: match.label, data: { path: match.data?.path, sessionId, line } },
    });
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
