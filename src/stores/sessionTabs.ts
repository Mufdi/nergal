import { atom } from "jotai";
import { createElement, useEffect, useState } from "react";
import { activeSessionIdAtom, paneLayoutAtom, sessionTabIdsAtom, workspacesAtom } from "./workspace";
import { paneIndexOf, sessionPaneCount } from "@/lib/paneLayout";
import { removeSessionsFromPanesAction, reopenPaneAction } from "./panes";
import { appStore } from "./jotaiStore";
import { dismissToast, toastsAtom } from "./toast";
import * as terminalService from "@/components/terminal/terminalService";
import { pruneSessionStateAction } from "./sessionScope";
import { pruneConflictSessionAction } from "./conflict";
import { configAtom } from "./config";
import { LEADER_DEFAULT_KEYS } from "@/lib/keymap";
import { shortcutHint, withHint } from "@/lib/shortcutHint";
import { copyFilesBeforePrune } from "@/lib/fileWork";

const SOFT_CLOSE_TTL_MS = 5_000;

export const REOPEN_TAB_DEFAULT_KEYS = "ctrl+shift+t";

// The registry imports this module, so the toast cannot read the binding from it.
const UNDO_BINDINGS = [
  { id: "leader", keys: LEADER_DEFAULT_KEYS },
  { id: "reopen-tab", keys: REOPEN_TAB_DEFAULT_KEYS },
];

/// Live countdown of an Undo toast. It ticks itself so the toast is not replaced each second.
/// Built with `createElement` because moving this file to .tsx would force import-path updates.
export function CountdownLabel({ sessionName, deadline }: { sessionName: string; deadline: number }) {
  const [now, setNow] = useState(() => Date.now());
  // Said once: the ticking number is hidden so a screen reader does not announce every second.
  const [total] = useState(() => Math.ceil((deadline - Date.now()) / 1000));
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 200);
    return () => clearInterval(id);
  }, []);
  const remainingMs = Math.max(0, deadline - now);
  const seconds = Math.ceil(remainingMs / 1000);
  const lead = `"${sessionName}" — undo within `;
  return createElement(
    "span",
    null,
    createElement(
      "span",
      { "aria-hidden": true },
      lead,
      createElement(
        "span",
        { style: { fontVariantNumeric: "tabular-nums", fontWeight: 600 } },
        `${seconds}s`,
      ),
    ),
    createElement("span", { className: "sr-only" }, `${lead}${total} seconds`),
  );
}

/// Snapshot captured at soft-close time so the undo can restore the session
/// to its prior position in the tab bar and re-activate it without spawning
/// a new PTY. The terminalService entry stays alive (just `display:none`) for
/// the TTL window — undo is therefore instant.
export interface PendingSessionClose {
  sessionId: string;
  /// Original index in `sessionTabIdsAtom`. Used so undo restores at the
  /// same slot rather than appending at the end.
  tabIndex: number;
  /// Whether this session was the active one when closed; controls whether
  /// undo also flips `activeSessionIdAtom` back.
  wasActive: boolean;
  /// Active session at close-time. Restored on undo so the visible session
  /// returns to whatever the user was on before pressing Ctrl+W.
  prevActiveId: string | null;
  /// New active session chosen at close-time (the one focused after the
  /// close). Carried so undo can revert that switch as well.
  closeActiveId: string | null;
  paneIndex: number;
  wasMultiPane: boolean;
  wasFocusedPane: boolean;
  closedAt: number;
  toastId: string;
}

export const pendingSessionClosesAtom = atom<PendingSessionClose[]>([]);

/// Timers live outside Jotai state — they're disposable resources, not data.
/// Keyed by sessionId; replaced if the same session is somehow soft-closed
/// twice (shouldn't happen, but defensive).
const finalizeTimers = new Map<string, ReturnType<typeof setTimeout>>();

function clearTimerFor(sessionId: string): void {
  const handle = finalizeTimers.get(sessionId);
  if (handle !== undefined) {
    clearTimeout(handle);
    finalizeTimers.delete(sessionId);
  }
}

function findSessionName(sessionId: string): string {
  const workspaces = appStore.get(workspacesAtom);
  for (const ws of workspaces) {
    for (const s of ws.sessions) {
      if (s.id === sessionId) return s.name;
    }
  }
  return "Session";
}

/// Soft-close a session tab: removes it from the tab bar and triggers a 5s
/// finalize timer. The PTY and terminal entry stay alive during the window
/// so `undoSessionCloseAction` can restore the session instantly. Shows an
/// action toast with an Undo button. No-op if the session isn't currently
/// in the tab bar.
export const softCloseSessionAction = atom(null, (get, set, sessionId: string) => {
  const tabIds = get(sessionTabIdsAtom);
  const tabIndex = tabIds.indexOf(sessionId);
  if (tabIndex === -1) return;

  const prevActiveId = get(activeSessionIdAtom);
  const wasActive = prevActiveId === sessionId;
  const layoutBefore = get(paneLayoutAtom);
  const paneIndex = paneIndexOf(layoutBefore, sessionId);
  const wasMultiPane = sessionPaneCount(layoutBefore) >= 2;
  const wasFocusedPane = paneIndex >= 0 && paneIndex === layoutBefore.focusedIndex;

  const remaining = tabIds.filter((id) => id !== sessionId);
  set(sessionTabIdsAtom, remaining);

  const closedPane = set(removeSessionsFromPanesAction, [sessionId]);

  let closeActiveId: string | null = get(activeSessionIdAtom);
  if (wasActive && !closedPane) {
    /// Mirror TopBar's prior behaviour: focus the now-rightmost tab, or null
    /// if no tabs remain. The right panel's empty-state covers the null case.
    closeActiveId = remaining.length > 0 ? remaining[remaining.length - 1] : null;
    set(activeSessionIdAtom, closeActiveId);
  }

  const sessionName = findSessionName(sessionId);
  const deadline = Date.now() + SOFT_CLOSE_TTL_MS;
  const undoHint = shortcutHint("reopen-tab", UNDO_BINDINGS, get(configAtom).keymap_overrides ?? {});
  const replaced = get(pendingSessionClosesAtom).find((p) => p.sessionId === sessionId);
  if (replaced) dismissToast(replaced.toastId);
  const toastId = set(toastsAtom, {
    message: "Session closed",
    description: createElement(CountdownLabel, { sessionName, deadline }),
    historyDescription: sessionName,
    type: "info",
    duration: null,
    action: {
      label: withHint("Undo", undoHint),
      onClick: () => appStore.set(undoSessionCloseAction, sessionId),
    },
  });

  set(pendingSessionClosesAtom, (prev) => [
    ...prev.filter((p) => p.sessionId !== sessionId),
    {
      sessionId,
      tabIndex,
      wasActive,
      prevActiveId,
      closeActiveId,
      paneIndex,
      wasMultiPane,
      wasFocusedPane,
      closedAt: Date.now(),
      toastId,
    },
  ]);

  clearTimerFor(sessionId);
  const handle = setTimeout(() => {
    appStore.set(finalizeSessionCloseAction, sessionId);
  }, SOFT_CLOSE_TTL_MS);
  finalizeTimers.set(sessionId, handle);
});

/// Ends the grace window of these closes without destroying or restoring anything.
export const endPendingClosesAction = atom(null, (get, set, sessionIds: string[]) => {
  const pending = get(pendingSessionClosesAtom);
  const ended = pending.filter((p) => sessionIds.includes(p.sessionId));
  if (ended.length === 0) return;
  for (const p of ended) {
    clearTimerFor(p.sessionId);
    dismissToast(p.toastId);
  }
  set(
    pendingSessionClosesAtom,
    pending.filter((p) => !ended.includes(p)),
  );
});

/// Restore a soft-closed session: re-inserts it into the tab bar at its
/// original index, re-activates it if it was active at close-time, cancels
/// the finalize timer, and dismisses the undo toast. Without an arg, pops
/// the most recent pending close (LIFO) — this is what Ctrl+Shift+T uses.
export const undoSessionCloseAction = atom(null, (get, set, sessionId?: string) => {
  const pending = get(pendingSessionClosesAtom);
  if (pending.length === 0) return;

  const target = sessionId
    ? pending.find((p) => p.sessionId === sessionId)
    : pending[pending.length - 1];
  if (!target) return;

  clearTimerFor(target.sessionId);
  dismissToast(target.toastId);

  set(sessionTabIdsAtom, (prev) => {
    if (prev.includes(target.sessionId)) return prev;
    const next = [...prev];
    const insertAt = Math.min(target.tabIndex, next.length);
    next.splice(insertAt, 0, target.sessionId);
    return next;
  });

  if (target.wasMultiPane && target.paneIndex >= 0) {
    set(reopenPaneAction, {
      sessionId: target.sessionId,
      index: target.paneIndex,
      focus: target.wasFocusedPane,
    });
  } else if (target.wasActive) {
    set(activeSessionIdAtom, target.sessionId);
  }

  set(pendingSessionClosesAtom, (prev) => prev.filter((p) => p.sessionId !== target.sessionId));
});

/// Permanently destroy a soft-closed session: kills the PTY, removes the
/// terminal container, drops the pending entry, and reclaims every
/// session-keyed store map. Called by the finalize timer; idempotent.
export const finalizeSessionCloseAction = atom(null, (get, set, sessionId: string, copied?: boolean) => {
  clearTimerFor(sessionId);
  const pending = get(pendingSessionClosesAtom);
  const entry = pending.find((p) => p.sessionId === sessionId);
  if (!entry) return;

  // Safety net for the reopen subscription below: a session back in a tab or a pane is the one the
  // user is looking at, and destroying it would kill the PTY its pane shows.
  const reopened =
    get(sessionTabIdsAtom).includes(sessionId) || paneIndexOf(get(paneLayoutAtom), sessionId) >= 0;
  if (reopened) {
    set(endPendingClosesAction, [sessionId]);
    return;
  }

  const copying = copied ? null : copyFilesBeforePrune([sessionId]);
  if (copying) {
    void copying.then(() => {
      // An undo and a new close during the copy own a new grace window.
      if (appStore.get(pendingSessionClosesAtom).includes(entry)) {
        appStore.set(finalizeSessionCloseAction, sessionId, true);
      }
    });
    return;
  }

  dismissToast(entry.toastId);
  terminalService.destroy(sessionId);
  set(pruneSessionStateAction, sessionId);
  set(pruneConflictSessionAction, sessionId);
  set(pendingSessionClosesAtom, pending.filter((p) => p.sessionId !== sessionId));
});

/// True if there's at least one session in the soft-close window. Used by
/// the Ctrl+Shift+T handler to decide whether to undo a session-close vs
/// fall through to the panel-tab reopen stack.
export const hasPendingSessionCloseAtom = atom((get) => get(pendingSessionClosesAtom).length > 0);

// Reopening from the sidebar or into a pane bypasses Undo; without this the finalize timer would
// still fire, and reopen-last would spend itself on a session that is already open.
function dropReopenedCloses(): void {
  const pending = appStore.get(pendingSessionClosesAtom);
  if (pending.length === 0) return;
  const tabs = appStore.get(sessionTabIdsAtom);
  const layout = appStore.get(paneLayoutAtom);
  const reopened = pending.filter(
    (p) => tabs.includes(p.sessionId) || paneIndexOf(layout, p.sessionId) >= 0,
  );
  appStore.set(
    endPendingClosesAction,
    reopened.map((p) => p.sessionId),
  );
}

const unsubscribeReopenWatch = [
  appStore.sub(sessionTabIdsAtom, dropReopenedCloses),
  appStore.sub(paneLayoutAtom, dropReopenedCloses),
];
import.meta.hot?.dispose(() => {
  for (const unsubscribe of unsubscribeReopenWatch) unsubscribe();
});
