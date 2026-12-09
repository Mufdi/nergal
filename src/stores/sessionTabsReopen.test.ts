import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
const destroyMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: destroyMock }));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { sessionScopedMapAtom } from "./sessionScope";
import {
  pendingSessionClosesAtom,
  softCloseSessionAction,
  undoSessionCloseAction,
} from "./sessionTabs";
import { activeSessionIdAtom, paneLayoutAtom, sessionTabIdsAtom } from "./workspace";

const TTL_MS = 5_000;
const probeAtom = sessionScopedMapAtom<string>();

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const pendingIds = () => appStore.get(pendingSessionClosesAtom).map((p) => p.sessionId);

beforeEach(() => {
  vi.useFakeTimers();
  destroyMock.mockClear();
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(pendingSessionClosesAtom, []);
  appStore.set(probeAtom, { s1: "keep", s2: "keep" });
});

afterEach(() => {
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
});

function closeS2() {
  appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
  appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
  appStore.set(softCloseSessionAction, "s2");
}

describe("finalize of a soft close whose session was reopened", () => {
  it("keeps a session that became active again through the tab bar", () => {
    closeS2();
    appStore.set(sessionTabIdsAtom, (prev) => [...prev, "s2"]);
    appStore.set(activeSessionIdAtom, "s2");

    vi.advanceTimersByTime(TTL_MS + 1);

    expect(destroyMock).not.toHaveBeenCalledWith("s2");
    expect(appStore.get(sessionTabIdsAtom)).toContain("s2");
    expect(pendingIds()).not.toContain("s2");
    expect(appStore.get(probeAtom).s2).toBe("keep");
    expect(sileoMock.dismiss).toHaveBeenCalledWith("toast-id");
  });

  it("keeps a session reopened only in a pane", () => {
    closeS2();
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    expect(appStore.get(sessionTabIdsAtom)).not.toContain("s2");

    vi.advanceTimersByTime(TTL_MS + 1);

    expect(destroyMock).not.toHaveBeenCalledWith("s2");
    expect(pendingIds()).not.toContain("s2");
    expect(appStore.get(probeAtom).s2).toBe("keep");
  });

  it("still destroys and prunes a session that stays closed", () => {
    closeS2();

    vi.advanceTimersByTime(TTL_MS + 1);

    expect(destroyMock).toHaveBeenCalledWith("s2");
    expect(pendingIds()).not.toContain("s2");
    expect(appStore.get(probeAtom).s2).toBeUndefined();
  });
});

describe("undo of a soft close whose session was already reopened", () => {
  it("adds no second tab, no extra pane, and never destroys the session", () => {
    closeS2();
    appStore.set(sessionTabIdsAtom, (prev) => [...prev, "s2"]);
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));

    appStore.set(undoSessionCloseAction, "s2");

    expect(appStore.get(sessionTabIdsAtom).filter((id) => id === "s2")).toHaveLength(1);
    expect(sessionsOf().filter((id) => id === "s2")).toHaveLength(1);
    expect(sessionsOf()).toHaveLength(2);
    expect(pendingIds()).not.toContain("s2");

    vi.advanceTimersByTime(TTL_MS + 1);
    expect(destroyMock).not.toHaveBeenCalledWith("s2");
  });

  it("adds no pane when the session is open only in a pane", () => {
    closeS2();
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));

    appStore.set(undoSessionCloseAction, "s2");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(pendingIds()).not.toContain("s2");
    expect(sileoMock.dismiss).toHaveBeenCalledWith("toast-id");

    vi.advanceTimersByTime(TTL_MS + 1);
    expect(destroyMock).not.toHaveBeenCalledWith("s2");
  });
});
