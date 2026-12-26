import { appStore } from "@/stores/jotaiStore";
import { invoke } from "@/lib/tauri";
import { activeSessionIdAtom, workspacesAtom, type Session, type Workspace } from "@/stores/workspace";
import {
  DELETE_FINALIZES_IN_MS,
  deleteSessionWithGraceAction,
  deleteWorkspaceWithGraceAction,
  isPendingDelete,
  pendingDeleteIds,
} from "@/stores/pendingDeletes";
import { transitionAfterCleanupAction } from "@/stores/git";
import { refuse } from "./refuse";
import type { CtlHandlers } from "./runRequest";

function sessionInWindow(sessionId: unknown): Session | undefined {
  for (const ws of appStore.get(workspacesAtom)) {
    const found = ws.sessions.find((s) => s.id === sessionId);
    if (found) return found;
  }
  return undefined;
}

export const internalHandlers: CtlHandlers = {
  "ui.workspace-upsert": (args) => {
    const { sessionIds: hidden, workspaceIds } = pendingDeleteIds();
    const raw = args.workspace as Workspace;
    if (workspaceIds.includes(raw.id)) return { shown: false };
    const incoming = { ...raw, sessions: raw.sessions.filter((s) => !hidden.includes(s.id)) };
    appStore.set(workspacesAtom, (prev) =>
      prev.some((w) => w.id === incoming.id)
        ? prev.map((w) => (w.id === incoming.id ? incoming : w))
        : [...prev, incoming],
    );
    return { shown: true };
  },

  "ui.workspaces-reordered": (args) => {
    const order = (args.ordered_ids as string[]).slice();
    appStore.set(workspacesAtom, (prev) => {
      const rank = (id: string) => {
        const at = order.indexOf(id);
        return at < 0 ? order.length : at;
      };
      return [...prev].sort((a, b) => rank(a.id) - rank(b.id));
    });
    return { shown: true };
  },

  "ui.session-renamed": (args) => {
    const sessionId = String(args.session_id);
    if (!sessionInWindow(sessionId)) return { shown: false };
    const name = String(args.name);
    appStore.set(workspacesAtom, (prev) =>
      prev.map((w) => ({ ...w, sessions: w.sessions.map((s) => (s.id === sessionId ? { ...s, name } : s)) })),
    );
    return { shown: true };
  },

  "ui.session-delete": (args) => {
    const session = sessionInWindow(args.session_id);
    if (!session) {
      if (isPendingDelete(String(args.session_id))) throw refuse("pending_delete", "the session is already being deleted");
      throw refuse("not_in_window", "the window does not list that session; reload the window");
    }
    appStore.set(deleteSessionWithGraceAction, session);
    return { scheduled: true, finalizes_in_ms: DELETE_FINALIZES_IN_MS };
  },

  "ui.workspace-delete": (args) => {
    const workspace = appStore.get(workspacesAtom).find((w) => w.id === args.workspace_id);
    if (!workspace) {
      if (isPendingDelete(String(args.workspace_id))) throw refuse("pending_delete", "the workspace is already being deleted");
      throw refuse("not_in_window", "the window does not list that workspace; reload the window");
    }
    const accepted = args.accepted_loss_session_ids;
    appStore.set(
      deleteWorkspaceWithGraceAction,
      workspace,
      Array.isArray(accepted) ? accepted.filter((id): id is string => typeof id === "string") : [],
    );
    return { scheduled: true, finalizes_in_ms: DELETE_FINALIZES_IN_MS };
  },

  "ui.openspec-retarget": async (args) => {
    const sessionId = appStore.get(activeSessionIdAtom);
    const session = sessionInWindow(sessionId);
    if (!session || session.workspace_id !== args.workspace_id) return { restarted: false };
    await invoke("watch_openspec_for_session", { sessionId: session.id }).catch(() => {});
    return { restarted: true };
  },

  "session.removed": async (args) => {
    const deletedSessionId = String(args.session_id);
    const active = appStore.get(activeSessionIdAtom);
    const otherSessionHasFocus = active !== null && active !== deletedSessionId;
    await appStore.set(transitionAfterCleanupAction, {
      deletedSessionId,
      workspaceId: String(args.workspace_id),
      warnings: Array.isArray(args.warnings) ? args.warnings.map(String) : [],
      archivedPlansPath: typeof args.archived_plans_path === "string" ? args.archived_plans_path : null,
      ...(otherSessionHasFocus ? { keepFocus: true } : {}),
    });
    return { removed: true };
  },

  "ui.pending-deletes": () => {
    const { sessionIds, workspaceIds } = pendingDeleteIds();
    return { session_ids: sessionIds, workspace_ids: workspaceIds };
  },
};
