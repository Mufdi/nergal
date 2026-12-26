import { atom } from "jotai";
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { copyFilesBeforePrune } from "@/lib/fileWork";
import { invoke } from "@/lib/tauri";
import * as terminalService from "@/components/terminal/terminalService";
import { pruneConflictSessionAction } from "./conflict";
import { appStore } from "./jotaiStore";
import { removeSessionsFromPanesAction } from "./panes";
import { pruneSessionStateAction } from "./sessionScope";
import { endPendingClosesAction } from "./sessionTabs";
import { toastsAtom } from "./toast";
import { activeSessionIdAtom, sessionTabIdsAtom, workspacesAtom, type Workspace } from "./workspace";

export const archivedWorkspacesAtom = atom<Workspace[]>([]);

const inFlight = new Set<string>();

const listed = (workspaceId: string) => appStore.get(workspacesAtom).find((w) => w.id === workspaceId);

function reportFailure(message: string, error: unknown): void {
  appStore.set(toastsAtom, { type: "error", message, description: String(error) });
}

export async function loadArchivedWorkspaces(): Promise<void> {
  try {
    const archived = await invoke<Workspace[]>("get_archived_workspaces");
    appStore.set(archivedWorkspacesAtom, archived);
  } catch (e) {
    reportFailure("Could not load archived workspaces", e);
  }
}

function dialogBody(workspace: Workspace, sessionNames: string[]): string {
  const items = sessionNames.map((name) => `<li>${escapeHtml(name)}</li>`).join("");
  return [
    `<strong>${escapeHtml(workspace.name)}</strong> has running sessions:`,
    `<ul class="list-disc pl-4">${items}</ul>`,
    '<p class="mt-2">Archiving closes these sessions. You can resume them after you restore the workspace.</p>',
  ].join("");
}

function confirmClose(workspace: Workspace, sessionNames: string[]): Promise<boolean> {
  return confirm({
    title: "Archive workspace?",
    body: dialogBody(workspace, sessionNames),
    confirmLabel: "Archive",
    cancelLabel: "Cancel",
    kind: "warning",
    enterConfirms: false,
  });
}

async function closeSessions(sessionIds: string[]): Promise<void> {
  const activeId = appStore.get(activeSessionIdAtom);
  appStore.set(endPendingClosesAction, sessionIds);
  appStore.set(sessionTabIdsAtom, (prev) => prev.filter((id) => !sessionIds.includes(id)));
  const closedPane = appStore.set(removeSessionsFromPanesAction, sessionIds);
  if (activeId !== null && sessionIds.includes(activeId) && !closedPane) {
    appStore.set(activeSessionIdAtom, null);
  }
  const copying = copyFilesBeforePrune(sessionIds);
  if (copying) await copying;
  for (const id of sessionIds) {
    terminalService.destroy(id);
    appStore.set(pruneSessionStateAction, id);
    appStore.set(pruneConflictSessionAction, id);
  }
}

export async function archiveWorkspace(workspaceId: string): Promise<void> {
  if (inFlight.has(workspaceId)) return;
  inFlight.add(workspaceId);
  try {
    const live = await invoke<string[]>("cross_session_live_sessions");
    const asked = listed(workspaceId);
    if (!asked) return;
    const shells = await Promise.all(
      asked.sessions.map((s) => invoke<string[]>("list_aux_shells", { sessionId: s.id })),
    );
    const running = asked.sessions.filter((s, i) => live.includes(s.id) || shells[i].length > 0);
    if (running.length > 0 && !(await confirmClose(asked, running.map((s) => s.name)))) return;
    if (!listed(workspaceId)) return;
    await invoke("archive_workspace", { workspaceId });
    // Read now, not at the click: sessions can start while the dialog is open.
    const current = listed(workspaceId) ?? asked;
    appStore.set(workspacesAtom, (prev) => prev.filter((w) => w.id !== workspaceId));
    appStore.set(archivedWorkspacesAtom, (prev) => [...prev.filter((w) => w.id !== workspaceId), current]);
    await closeSessions(current.sessions.map((s) => s.id));
  } catch (e) {
    reportFailure("Could not archive workspace", e);
  } finally {
    inFlight.delete(workspaceId);
  }
}

export async function restoreWorkspace(workspaceId: string): Promise<void> {
  if (inFlight.has(workspaceId)) return;
  inFlight.add(workspaceId);
  try {
    // Only this workspace is inserted: a full reload would bring back one that waits for its delete.
    const restored = await invoke<Workspace>("restore_workspace", { workspaceId });
    appStore.set(workspacesAtom, (prev) => [...prev.filter((w) => w.id !== workspaceId), restored]);
    appStore.set(archivedWorkspacesAtom, (prev) => prev.filter((w) => w.id !== workspaceId));
  } catch (e) {
    reportFailure("Could not restore workspace", e);
  } finally {
    inFlight.delete(workspaceId);
  }
}
