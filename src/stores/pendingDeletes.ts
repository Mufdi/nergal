import { atom } from "jotai";
import { createElement } from "react";
import {
  workspacesAtom,
  activeSessionIdAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
  type Session,
  type Workspace,
} from "./workspace";
import { appStore } from "./jotaiStore";
import { CountdownLabel, endPendingClosesAction } from "./sessionTabs";
import { reopenPaneAction, removeSessionsFromPanesAction } from "./panes";
import { paneIndexOf, sessionPaneCount, type PaneLayout } from "@/lib/paneLayout";
import * as terminalService from "@/components/terminal/terminalService";
import { invoke } from "@/lib/tauri";
import { pruneSessionStateAction } from "./sessionScope";
import { pruneConflictSessionAction } from "./conflict";
import { dismissToast, toastsAtom } from "./toast";
import { copyFilesBeforePrune } from "@/lib/fileWork";
import { confirm as swalConfirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";

const DELETE_GRACE_MS = 5_000;
/// Slack between the countdown reaching 0 and the physical deletion, so an
/// Undo clicked at the last visible second still lands before the timer.
const FINALIZE_SLACK_MS = 2_000;

/// A deferred deletion: its grace timer plus the awaitable finalize that
/// performs the real destruction (PTY kill + prune + backend delete). Kept
/// outside Jotai — timers are disposable resources, not state. `finalize` is
/// stored so a shutdown hook can drain it synchronously on app close (BUG-28).
interface PendingDelete {
  kind: "session" | "workspace";
  memberSessionIds: string[];
  /// Where Undo puts a workspace, once a reload has moved the others around it.
  position?: number;
  timer: ReturnType<typeof setTimeout>;
  finalize: () => Promise<void>;
}
const pending = new Map<string, PendingDelete>();
/// Deletes whose grace timer fired: no longer undoable, but the exit still has to wait for them.
const finalizing = new Set<Promise<void>>();

function runFinalize(finalize: () => Promise<void>): void {
  const run = finalize();
  finalizing.add(run);
  void run.finally(() => finalizing.delete(run));
}

export const DELETE_FINALIZES_IN_MS = DELETE_GRACE_MS + FINALIZE_SLACK_MS;

export function isPendingDelete(id: string): boolean {
  return pending.has(id);
}

/// An id that is listed in the window again was restored (Undo), so it is no
/// longer inside its grace window even if a stale entry lingers. A workspace in
/// its window takes its sessions with it: they are no longer targets either.
export function pendingDeleteIds(): { sessionIds: string[]; workspaceIds: string[] } {
  const listed = new Set<string>();
  for (const ws of appStore.get(workspacesAtom)) {
    listed.add(ws.id);
    for (const session of ws.sessions) listed.add(session.id);
  }
  const sessionIds = new Set<string>();
  const workspaceIds: string[] = [];
  for (const [id, entry] of pending) {
    if (listed.has(id)) continue;
    if (entry.kind === "session") {
      sessionIds.add(id);
      continue;
    }
    workspaceIds.push(id);
    for (const memberId of entry.memberSessionIds) sessionIds.add(memberId);
  }
  return { sessionIds: [...sessionIds], workspaceIds };
}

function cancelTimer(key: string): boolean {
  const entry = pending.get(key);
  if (entry === undefined) return false;
  clearTimeout(entry.timer);
  pending.delete(key);
  return true;
}

/// True while at least one deletion is still inside its grace window.
export function hasPendingDeletes(): boolean {
  return pending.size > 0;
}

/// Runs every still-pending deletion's finalize immediately, awaiting the
/// backend deletes. Wired to the window-close hook so a close during the
/// grace window doesn't strand the delete (leaving the workspace to reappear
/// and its worktree/branch orphaned). Undo is impossible past this point by
/// construction — the app is exiting.
export async function flushPendingDeletes(): Promise<void> {
  const entries = Array.from(pending.values());
  pending.clear();
  await Promise.all([
    ...entries.map((e) => {
      clearTimeout(e.timer);
      // Never reject: a rejected finalize would bubble to the close hook and
      // stop it from destroying the window.
      return e.finalize().catch(() => {});
    }),
    ...[...finalizing].map((run) => run.catch(() => {})),
  ]);
}

type CleanupNoticeKind = "worktree_left" | "branch_kept" | "branch_deleted";

interface CleanupNotice {
  kind: CleanupNoticeKind;
  message: string;
}

const NOTICE_TITLES: Record<CleanupNoticeKind, { message: string; type: "error" | "info" }> = {
  worktree_left: { message: "Worktree left on disk", type: "error" },
  branch_kept: { message: "Branch kept", type: "info" },
  branch_deleted: { message: "Branch deleted", type: "info" },
};

export function noticeToast(notice: CleanupNotice): {
  message: string;
  description: string;
  type: "error" | "info";
} {
  return { ...NOTICE_TITLES[notice.kind], description: notice.message };
}

const PLURAL_TITLES: Record<CleanupNoticeKind, string> = {
  worktree_left: "Worktrees left on disk",
  branch_kept: "Branches kept",
  branch_deleted: "Branches deleted",
};

/// The backend still holds a workspace inside its Undo window; a reload must not list it again.
function withoutPendingWorkspaces(restored: Workspace[]): Workspace[] {
  return restored.filter((w, index) => {
    const entry = pending.get(w.id);
    if (entry?.kind !== "workspace") return true;
    entry.position = index;
    return false;
  });
}

/// One toast per kind: the toast store drops the oldest beyond 3, and a restore command is in one of them.
function reportWorkspaceNotices(notices: CleanupNotice[]): void {
  for (const kind of Object.keys(NOTICE_TITLES) as CleanupNoticeKind[]) {
    const messages = notices.filter((n) => n.kind === kind).map((n) => n.message);
    if (messages.length === 0) continue;
    const toast = noticeToast({ kind, message: messages.join("\n") });
    if (messages.length > 1) toast.message = PLURAL_TITLES[kind];
    appStore.set(toastsAtom, toast);
  }
}

function deleteFailure(e: unknown): { message: string; notices: CleanupNotice[] } {
  if (e !== null && typeof e === "object" && "message" in e) {
    const { message, notices } = e as { message: unknown; notices?: CleanupNotice[] };
    return { message: String(message), notices: notices ?? [] };
  }
  return { message: String(e), notices: [] };
}

function tooLateToast(): void {
  appStore.set(toastsAtom, { message: "Too late", description: "Already deleted.", type: "error" });
}

interface PaneSlot {
  sessionId: string;
  index: number;
  focused: boolean;
}

function paneSlotOf(layout: PaneLayout, sessionId: string): PaneSlot | null {
  if (sessionPaneCount(layout) < 2) return null;
  const index = paneIndexOf(layout, sessionId);
  return index < 0 ? null : { sessionId, index, focused: index === layout.focusedIndex };
}

/// A multi-pane delete closed the pane, so undo reopens it at its old slot
/// instead of writing the id into whichever pane is focused now. With one pane
/// the plain activation is today's behavior.
function restorePanes(slots: PaneSlot[], fallbackActivate: string | null): void {
  if (slots.length === 0) {
    if (fallbackActivate) appStore.set(activeSessionIdAtom, fallbackActivate);
    return;
  }
  for (const slot of [...slots].sort((a, b) => a.index - b.index)) {
    appStore.set(reopenPaneAction, {
      sessionId: slot.sessionId,
      index: slot.index,
      focus: slot.focused,
    });
  }
}

function insertAt<T>(list: T[], item: T, index: number): T[] {
  const next = [...list];
  next.splice(Math.min(index, next.length), 0, item);
  return next;
}

/// Removes the session from the UI immediately but defers the destructive
/// part (PTY kill + DB delete + worktree removal) for a grace window with
/// an Undo toast. The PTY keeps running during the window, so undo is
/// instant and lossless.
export const deleteSessionWithGraceAction = atom(null, (get, set, session: Session) => {
  const workspaces = get(workspacesAtom);
  const ws = workspaces.find((w) => w.sessions.some((s) => s.id === session.id));
  if (!ws) return;
  const sessionIndex = ws.sessions.findIndex((s) => s.id === session.id);
  const tabIndex = get(sessionTabIdsAtom).indexOf(session.id);
  const wasActive = get(activeSessionIdAtom) === session.id;
  const paneSlot = paneSlotOf(get(paneLayoutAtom), session.id);
  const wsId = ws.id;
  // A pending close would offer an Undo for a session this delete removes, and destroy its terminal
  // while the delete can still be undone.
  set(endPendingClosesAction, [session.id]);

  set(workspacesAtom, (prev) =>
    prev.map((w) => ({ ...w, sessions: w.sessions.filter((s) => s.id !== session.id) })),
  );
  set(sessionTabIdsAtom, (prev) => prev.filter((id) => id !== session.id));
  const closedPane = set(removeSessionsFromPanesAction, [session.id]);
  if (wasActive && !closedPane) set(activeSessionIdAtom, null);

  const deadline = Date.now() + DELETE_GRACE_MS;
  const toastId = set(toastsAtom, {
    message: "Session deleted",
    description: createElement(CountdownLabel, { sessionName: session.name, deadline }),
    historyDescription: session.name,
    type: "info",
    duration: null,
    action: {
      label: "Undo",
      onClick: () => {
        if (!cancelTimer(session.id)) {
          tooLateToast();
          return;
        }
        appStore.set(workspacesAtom, (prev) =>
          prev.map((w) => {
            if (w.id !== wsId || w.sessions.some((s) => s.id === session.id)) return w;
            return { ...w, sessions: insertAt(w.sessions, session, sessionIndex) };
          }),
        );
        if (tabIndex !== -1) {
          appStore.set(sessionTabIdsAtom, (prev) =>
            prev.includes(session.id) ? prev : insertAt(prev, session.id, tabIndex),
          );
        }
        restorePanes(paneSlot ? [paneSlot] : [], wasActive ? session.id : null);
      },
    },
  });

  const finalize = async () => {
    pending.delete(session.id);
    dismissToast(toastId);
    const copying = copyFilesBeforePrune([session.id]);
    if (copying) await copying;
    terminalService.destroy(session.id);
    appStore.set(pruneSessionStateAction, session.id);
    appStore.set(pruneConflictSessionAction, session.id);
    try {
      const notices = await invoke<CleanupNotice[]>("delete_session", { sessionId: session.id });
      for (const notice of notices ?? []) appStore.set(toastsAtom, noticeToast(notice));
    } catch (e) {
      const restored = await invoke<Workspace[]>("get_workspaces").catch(() => undefined);
      if (restored) {
        appStore.set(workspacesAtom, withoutPendingWorkspaces(restored));
      } else {
        appStore.set(workspacesAtom, (prev) =>
          prev.map((w) => {
            if (w.id !== wsId || w.sessions.some((s) => s.id === session.id)) return w;
            return { ...w, sessions: insertAt(w.sessions, session, sessionIndex) };
          }),
        );
      }
      if (tabIndex !== -1) {
        appStore.set(sessionTabIdsAtom, (prev) =>
          prev.includes(session.id) ? prev : insertAt(prev, session.id, tabIndex),
        );
      }
      restorePanes(paneSlot ? [paneSlot] : [], wasActive ? session.id : null);
      appStore.set(toastsAtom, {
        message: "Could not delete session",
        description: e instanceof Error ? e.message : String(e),
        type: "error",
      });
    }
  };

  cancelTimer(session.id);
  pending.set(session.id, {
    kind: "session",
    memberSessionIds: [],
    finalize,
    timer: setTimeout(() => runFinalize(finalize), DELETE_FINALIZES_IN_MS),
  });
});

export async function confirmAndDeleteSession(
  session: Session,
  deleteWithGrace: (session: Session) => void,
): Promise<void> {
  const ok = await swalConfirm({
    title: "Delete session?",
    body: `<strong>${escapeHtml(session.name)}</strong> will be removed and its terminal closed.`,
    confirmLabel: "Delete",
    cancelLabel: "Cancel",
    kind: "warning",
    destructive: true,
  });
  if (ok) deleteWithGrace(session);
}

/// Workspace counterpart: hides the workspace (and its session tabs) for
/// the grace window before invoking the destructive delete_workspace.
export const deleteWorkspaceWithGraceAction = atom(null, (
  get,
  set,
  workspace: Workspace,
  acceptedLossSessionIds: string[] = [],
) => {
  const workspaces = get(workspacesAtom);
  const wsIndex = workspaces.findIndex((w) => w.id === workspace.id);
  if (wsIndex === -1) return;
  const sessionIds = new Set(workspace.sessions.map((s) => s.id));
  const prevTabIds = get(sessionTabIdsAtom);
  const activeId = get(activeSessionIdAtom);
  const activeInWs = activeId !== null && sessionIds.has(activeId);
  const layoutBefore = get(paneLayoutAtom);
  const paneSlots = [...sessionIds].flatMap((id) => paneSlotOf(layoutBefore, id) ?? []);

  set(endPendingClosesAction, [...sessionIds]);

  set(workspacesAtom, (prev) => prev.filter((w) => w.id !== workspace.id));
  set(sessionTabIdsAtom, (prev) => prev.filter((id) => !sessionIds.has(id)));
  const closedPane = set(removeSessionsFromPanesAction, [...sessionIds]);
  if (activeInWs && !closedPane) set(activeSessionIdAtom, null);

  const deadline = Date.now() + DELETE_GRACE_MS;
  const toastId = set(toastsAtom, {
    message: "Workspace removed",
    description: createElement(CountdownLabel, { sessionName: workspace.name, deadline }),
    historyDescription: workspace.name,
    type: "info",
    duration: null,
    action: {
      label: "Undo",
      onClick: () => {
        const position = pending.get(workspace.id)?.position ?? wsIndex;
        if (!cancelTimer(workspace.id)) {
          tooLateToast();
          return;
        }
        appStore.set(workspacesAtom, (prev) =>
          prev.some((w) => w.id === workspace.id) ? prev : insertAt(prev, workspace, position),
        );
        appStore.set(sessionTabIdsAtom, (prev) => {
          let next = prev;
          for (const [i, id] of prevTabIds.entries()) {
            if (sessionIds.has(id) && !next.includes(id)) next = insertAt(next, id, i);
          }
          return next;
        });
        restorePanes(paneSlots, activeInWs ? activeId : null);
      },
    },
  });

  const finalize = async () => {
    pending.delete(workspace.id);
    dismissToast(toastId);
    const copying = copyFilesBeforePrune([...sessionIds]);
    if (copying) await copying;
    for (const id of sessionIds) {
      terminalService.destroy(id);
      appStore.set(pruneSessionStateAction, id);
      appStore.set(pruneConflictSessionAction, id);
    }
    try {
      const notices = await invoke<CleanupNotice[]>("delete_workspace", {
        workspaceId: workspace.id,
        acceptedLossSessionIds,
      });
      reportWorkspaceNotices(notices ?? []);
    } catch (e) {
      const restored = await invoke<Workspace[]>("get_workspaces").catch(() => undefined);
      let cameBack = sessionIds;
      if (restored) {
        appStore.set(workspacesAtom, withoutPendingWorkspaces(restored));
        cameBack = new Set(
          restored.find((w) => w.id === workspace.id)?.sessions.map((s) => s.id) ?? [],
        );
      } else {
        appStore.set(workspacesAtom, (prev) =>
          prev.some((w) => w.id === workspace.id) ? prev : insertAt(prev, workspace, wsIndex),
        );
      }
      appStore.set(sessionTabIdsAtom, (prev) => {
        let next = prev;
        for (const [i, id] of prevTabIds.entries()) {
          if (cameBack.has(id) && !next.includes(id)) next = insertAt(next, id, i);
        }
        return next;
      });
      restorePanes(
        paneSlots.filter((slot) => cameBack.has(slot.sessionId)),
        activeInWs && activeId && cameBack.has(activeId) ? activeId : null,
      );
      const { message, notices } = deleteFailure(e);
      reportWorkspaceNotices(notices.filter((n) => n.kind !== "worktree_left"));
      // Inside the error toast so a partial delete raises at most 3 toasts.
      const left = notices.filter((n) => n.kind === "worktree_left").map((n) => n.message);
      appStore.set(toastsAtom, {
        message: "Could not delete workspace",
        description: [message, ...left].join("\n"),
        type: "error",
      });
    }
  };

  cancelTimer(workspace.id);
  pending.set(workspace.id, {
    kind: "workspace",
    memberSessionIds: [...sessionIds],
    finalize,
    timer: setTimeout(() => runFinalize(finalize), DELETE_FINALIZES_IN_MS),
  });
});
