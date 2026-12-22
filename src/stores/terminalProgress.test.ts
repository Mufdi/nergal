import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

vi.mock("@/components/terminal/terminalService", () => ({
  destroy: vi.fn(),
  hasTerminal: vi.fn(() => false),
}));

import type { TerminalAlertPayload, TerminalProgressPayload } from "@/lib/types";
import {
  applyTerminalProgress,
  handleTerminalProgress,
  progressExpired,
  rowProgress,
  rowProgressAtomFor,
  terminalProgressAtom,
  type ProgressEntry,
  type TerminalProgressRecord,
} from "./terminalProgress";
import { isSessionClosed, pruneSessionStateAction, reopenSessionState } from "./sessionScope";
import { finalizeSessionCloseAction, pendingSessionClosesAtom } from "./sessionTabs";
import { activeSessionIdAtom, workspacesAtom, type Workspace } from "./workspace";
import { handleBell, terminalBellAtom } from "./terminalAlerts";

function payload(over: Partial<TerminalProgressPayload> = {}): TerminalProgressPayload {
  return {
    term_key: "S1",
    session_id: "S1",
    pty_id: "P1",
    state: "normal",
    value: 40,
    ...over,
  };
}

function bellAlert(owner: string): TerminalAlertPayload {
  return { term_key: owner, session_id: owner, pty_id: "P1", kind: "bell", title: null, body: "" };
}

const removal = (over: Partial<TerminalProgressPayload> = {}) =>
  payload({ state: null, value: null, ...over });

function entry(over: Partial<ProgressEntry> = {}): ProgressEntry {
  return { state: "normal", value: 40, ptyId: "P1", updatedAt: 1000, ...over };
}

describe("applyTerminalProgress", () => {
  it("sets the entry under its owner and terminal key", () => {
    const next = applyTerminalProgress({}, payload(), 1000, true);
    expect(next).toEqual({ S1: { S1: entry() } });
  });

  it("an update replaces the entry and refreshes updatedAt", () => {
    const prev: TerminalProgressRecord = { S1: { S1: entry() } };
    const next = applyTerminalProgress(prev, payload({ state: "error", value: 60 }), 2500, true);
    expect(next.S1.S1).toEqual(entry({ state: "error", value: 60, updatedAt: 2500 }));
  });

  it("Removal clears the bar", () => {
    const prev: TerminalProgressRecord = { S1: { S1: entry() } };
    const next = applyTerminalProgress(prev, removal(), 2000, true);
    expect(next.S1?.S1).toBeUndefined();
  });

  it("A removal from another terminal or an older pty does not clear the state", () => {
    const prev: TerminalProgressRecord = { S1: { S1: entry() } };
    const next = applyTerminalProgress(prev, removal({ term_key: "S1::x1" }), 2000, true);
    expect(next).toEqual(prev);
  });

  it("A removal from a replaced pty is ignored", () => {
    const prev: TerminalProgressRecord = { S1: { S1: entry({ ptyId: "P2" }) } };
    expect(applyTerminalProgress(prev, removal({ pty_id: "P1" }), 2000, true)).toEqual(prev);
    expect(applyTerminalProgress(prev, removal({ pty_id: "P2" }), 2000, true).S1?.S1).toBeUndefined();
  });

  it("a free shell lives under the free bucket", () => {
    const next = applyTerminalProgress(
      {},
      payload({ term_key: "free::x9", session_id: null, pty_id: "P9" }),
      1000,
      true,
    );
    expect(next).toEqual({ free: { "free::x9": entry({ ptyId: "P9" }) } });
  });

  it("The first alert of a live session creates its entry", () => {
    expect(applyTerminalProgress({}, payload(), 1000, true).S1.S1.value).toBe(40);

    const store = createStore();
    store.set(activeSessionIdAtom, "S2");
    handleBell(store, bellAlert("tp-live"));
    expect(store.get(terminalBellAtom)["tp-live"]).toBeGreaterThan(0);
  });

  it("A removal never creates an entry", () => {
    expect(applyTerminalProgress({}, removal(), 1000, true)).toEqual({});
  });

  it("an update for an owner that is not live creates nothing", () => {
    expect(applyTerminalProgress({}, payload(), 1000, false)).toEqual({});
  });
});

describe("rowProgress", () => {
  const agent = entry({ updatedAt: 5 });
  const olderAux = entry({ updatedAt: 10, value: 10 });
  const newerAux = entry({ updatedAt: 20, value: 20 });

  it("the agent terminal wins over auxiliary shells", () => {
    const record = { S1: { S1: agent, "S1::x1": olderAux, "S1::x2": newerAux } };
    expect(rowProgress(record, "S1")).toEqual(agent);
  });

  it("without an agent entry the newest auxiliary shell shows", () => {
    const record = { S1: { "S1::x1": olderAux, "S1::x2": newerAux } };
    expect(rowProgress(record, "S1")).toEqual(newerAux);
  });

  it("a free shell has no row progress", () => {
    expect(rowProgress({ free: { "free::x9": agent } }, "free")).toBeNull();
  });
});

describe("progressExpired", () => {
  it("expires exactly at 15 seconds", () => {
    expect(progressExpired(0, 14_999)).toBe(false);
    expect(progressExpired(0, 15_000)).toBe(true);
  });
});

describe("handleTerminalProgress timers", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("Silence clears the bar after 15 seconds", () => {
    const store = createStore();
    handleTerminalProgress(store, payload({ term_key: "tp-silence", session_id: "tp-silence" }));
    vi.advanceTimersByTime(14_999);
    expect(store.get(terminalProgressAtom)["tp-silence"]?.["tp-silence"]).toBeDefined();
    vi.advanceTimersByTime(1);
    expect(store.get(terminalProgressAtom)["tp-silence"]?.["tp-silence"]).toBeUndefined();
  });

  it("A heartbeat keeps a steady bar alive", () => {
    const store = createStore();
    const beat = () =>
      handleTerminalProgress(store, payload({ term_key: "tp-beat", session_id: "tp-beat", value: 99 }));
    beat();
    vi.advanceTimersByTime(5_000);
    beat();
    vi.advanceTimersByTime(5_000);
    beat();
    vi.advanceTimersByTime(14_999);
    expect(store.get(terminalProgressAtom)["tp-beat"]?.["tp-beat"]).toBeDefined();
    vi.advanceTimersByTime(1);
    expect(store.get(terminalProgressAtom)["tp-beat"]?.["tp-beat"]).toBeUndefined();
  });

  it("Closing the session clears progress and timers", () => {
    const store = createStore();
    handleTerminalProgress(store, payload({ term_key: "tp-prune", session_id: "tp-prune" }));
    handleTerminalProgress(store, payload({ term_key: "tp-prune::x1", session_id: "tp-prune" }));
    expect(vi.getTimerCount()).toBe(2);
    store.set(pruneSessionStateAction, "tp-prune");
    expect(store.get(terminalProgressAtom)).toEqual({});
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("rowProgressAtomFor", () => {
  it("notifies only the subscriber of the owner that changed", () => {
    const store = createStore();
    const onS1 = vi.fn();
    store.sub(rowProgressAtomFor("rp-S1"), onS1);
    handleTerminalProgress(store, payload({ term_key: "rp-S2", session_id: "rp-S2" }));
    expect(onS1).not.toHaveBeenCalled();
    handleTerminalProgress(store, payload({ term_key: "rp-S1", session_id: "rp-S1" }));
    expect(onS1).toHaveBeenCalledTimes(1);
    expect(store.get(rowProgressAtomFor("rp-S1"))?.value).toBe(40);
  });
});

describe("closed sessions", () => {
  const workspace = (sessionId: string): Workspace => ({
    id: "w1",
    name: "w1",
    repo_path: "/repo",
    created_at: 1,
    is_git: true,
    sessions: [
      {
        id: sessionId,
        name: sessionId,
        workspace_id: "w1",
        worktree_path: null,
        worktree_branch: null,
        merge_target: null,
        status: "idle",
        created_at: 1,
        updated_at: 1,
      },
    ],
  });

  function closeWithTab(store: ReturnType<typeof createStore>, sessionId: string) {
    store.set(workspacesAtom, [workspace(sessionId)]);
    store.set(pendingSessionClosesAtom, [
      {
        sessionId,
        tabIndex: 0,
        wasActive: false,
        prevActiveId: null,
        closeActiveId: null,
        paneIndex: -1,
        wasMultiPane: false,
        wasFocusedPane: false,
        closedAt: 0,
        toastId: "toast",
      },
    ]);
    store.set(finalizeSessionCloseAction, sessionId);
  }

  it("Late alerts after a tab close", () => {
    const store = createStore();
    closeWithTab(store, "cs-tab");
    expect(isSessionClosed("cs-tab")).toBe(true);
    handleTerminalProgress(store, payload({ term_key: "cs-tab", session_id: "cs-tab" }));
    handleBell(store, bellAlert("cs-tab"));
    expect(store.get(terminalProgressAtom)).toEqual({});
    expect(store.get(terminalBellAtom)).toEqual({});
  });

  it("Late alerts after the session closed", () => {
    const store = createStore();
    store.set(pruneSessionStateAction, "cs-pruned");
    handleTerminalProgress(store, removal({ term_key: "cs-pruned", session_id: "cs-pruned" }));
    handleTerminalProgress(store, payload({ term_key: "cs-pruned", session_id: "cs-pruned" }));
    handleBell(store, bellAlert("cs-pruned"));
    expect(store.get(terminalProgressAtom)).toEqual({});
    expect(store.get(terminalBellAtom)).toEqual({});
  });

  it("A resumed session accepts alerts again", () => {
    const store = createStore();
    store.set(pruneSessionStateAction, "cs-resumed");
    reopenSessionState("cs-resumed");
    expect(isSessionClosed("cs-resumed")).toBe(false);
    handleTerminalProgress(store, payload({ term_key: "cs-resumed", session_id: "cs-resumed" }));
    handleBell(store, bellAlert("cs-resumed"));
    expect(store.get(terminalProgressAtom)["cs-resumed"]?.["cs-resumed"]?.value).toBe(40);
    expect(store.get(terminalBellAtom)["cs-resumed"]).toBeGreaterThan(0);
  });

  it("the free shell bucket is always live", () => {
    const store = createStore();
    handleTerminalProgress(
      store,
      payload({ term_key: "free::cs1", session_id: null, pty_id: "P9" }),
    );
    expect(store.get(terminalProgressAtom).free?.["free::cs1"]?.ptyId).toBe("P9");
  });
});
