import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

vi.mock("@/components/terminal/terminalService", () => ({
  destroy: vi.fn(),
  hasTerminal: vi.fn(() => false),
}));

import type { TerminalAlertPayload } from "@/lib/types";
import {
  applyBell,
  bellGlowActive,
  clearBell,
  handleBell,
  terminalBellAtom,
  watchBellActivation,
} from "./terminalAlerts";
import { pruneSessionStateAction } from "./sessionScope";
import { finalizeSessionCloseAction, pendingSessionClosesAtom } from "./sessionTabs";
import { activeSessionIdAtom, workspacesAtom } from "./workspace";

function bell(owner: string | null, termKey = owner ?? "free::x9"): TerminalAlertPayload {
  return { term_key: termKey, session_id: owner, pty_id: "P1", kind: "bell", title: null, body: "" };
}

describe("applyBell", () => {
  it("an inactive owner stores now plus 10 seconds", () => {
    expect(applyBell({}, "B", "A", 1000, true)).toEqual({ B: 11_000 });
  });

  it("the active session returns the same map", () => {
    const prev = { C: 5 };
    expect(applyBell(prev, "A", "A", 1000, true)).toBe(prev);
  });

  it("a free shell with a null owner is ignored", () => {
    const prev = { C: 5 };
    expect(applyBell(prev, null, "A", 1000, true)).toBe(prev);
  });

  it("a second bell restarts the expiry", () => {
    expect(applyBell({ B: 11_000 }, "B", "A", 7000, true)).toEqual({ B: 17_000 });
  });

  it("an owner that is not live gets no entry", () => {
    expect(applyBell({}, "B", "A", 1000, false)).toEqual({});
  });
});

describe("clearBell and bellGlowActive", () => {
  it("clearBell drops only that owner", () => {
    expect(clearBell({ B: 10, C: 20 }, "B")).toEqual({ C: 20 });
  });

  it("the glow is active until its expiry", () => {
    expect(bellGlowActive({ B: 11_000 }, "B", 10_999)).toBe(true);
    expect(bellGlowActive({ B: 11_000 }, "B", 11_000)).toBe(false);
    expect(bellGlowActive({}, "B", 0)).toBe(false);
  });
});

describe("handleBell timers", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  function storeWithActive(active: string) {
    const store = createStore();
    store.set(activeSessionIdAtom, active);
    return store;
  }

  it("the first bell of a live owner creates the entry and it is deleted 10 seconds later", () => {
    const store = storeWithActive("A");
    handleBell(store, bell("tb-first"));
    expect(store.get(terminalBellAtom)["tb-first"]).toBe(10_000);
    vi.advanceTimersByTime(9_999);
    expect(store.get(terminalBellAtom)["tb-first"]).toBe(10_000);
    vi.advanceTimersByTime(1);
    expect(store.get(terminalBellAtom)["tb-first"]).toBeUndefined();
  });

  it("a second bell at 6 seconds moves the expiry to 16 seconds", () => {
    const store = storeWithActive("A");
    handleBell(store, bell("tb-second"));
    vi.advanceTimersByTime(6_000);
    handleBell(store, bell("tb-second"));
    vi.advanceTimersByTime(9_999);
    expect(store.get(terminalBellAtom)["tb-second"]).toBe(16_000);
    vi.advanceTimersByTime(1);
    expect(store.get(terminalBellAtom)["tb-second"]).toBeUndefined();
  });

  it("an auxiliary shell bell glows its owner row", () => {
    const store = storeWithActive("A");
    handleBell(store, bell("tb-aux", "tb-aux::x1"));
    expect(store.get(terminalBellAtom)["tb-aux"]).toBe(10_000);
  });

  it("activating the session clears the glow and cancels the timer", () => {
    const store = storeWithActive("A");
    const stop = watchBellActivation(store);
    handleBell(store, bell("tb-activate"));
    expect(vi.getTimerCount()).toBe(1);
    store.set(activeSessionIdAtom, "tb-activate");
    expect(store.get(terminalBellAtom)["tb-activate"]).toBeUndefined();
    expect(vi.getTimerCount()).toBe(0);
    stop();
  });

  it("pruning the session cancels the timer", () => {
    const store = storeWithActive("A");
    handleBell(store, bell("tb-prune"));
    expect(vi.getTimerCount()).toBe(1);
    store.set(pruneSessionStateAction, "tb-prune");
    expect(store.get(terminalBellAtom)).toEqual({});
    expect(vi.getTimerCount()).toBe(0);
  });

  it("a bell for a pruned owner creates no entry", () => {
    const store = storeWithActive("A");
    store.set(pruneSessionStateAction, "tb-gone");
    handleBell(store, bell("tb-gone"));
    expect(store.get(terminalBellAtom)).toEqual({});
  });

  it("a late bell after a tab close creates no entry while the session is still listed", () => {
    const store = storeWithActive("A");
    store.set(workspacesAtom, [
      {
        id: "w1",
        name: "w1",
        repo_path: "/repo",
        created_at: 1,
        is_git: true,
        sessions: [
          {
            id: "tb-tab",
            name: "tb-tab",
            workspace_id: "w1",
            worktree_path: null,
            worktree_branch: null,
            merge_target: null,
            status: "idle",
            created_at: 1,
            updated_at: 1,
          },
        ],
      },
    ]);
    store.set(pendingSessionClosesAtom, [
      {
        sessionId: "tb-tab",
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
    store.set(finalizeSessionCloseAction, "tb-tab");
    handleBell(store, bell("tb-tab"));
    expect(store.get(terminalBellAtom)).toEqual({});
  });
});
