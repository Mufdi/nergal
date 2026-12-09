import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn((_opts?: unknown) => `toast-${Math.random()}`),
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
import { configAtom } from "./config";
import { appStore } from "./jotaiStore";
import { openInNewPaneAction } from "./panes";
import { openSessionAction } from "./sessionPlacement";
import {
  pendingSessionClosesAtom,
  softCloseSessionAction,
  undoSessionCloseAction,
} from "./sessionTabs";
import { paneLayoutAtom, sessionTabIdsAtom } from "./workspace";

const TTL_MS = 5_000;
const CAPACITY = 4;

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const pendingIds = () => appStore.get(pendingSessionClosesAtom).map((p) => p.sessionId);
const toastIdOf = (sessionId: string) =>
  appStore.get(pendingSessionClosesAtom).find((p) => p.sessionId === sessionId)?.toastId;
const isOpen = (id: string) =>
  appStore.get(sessionTabIdsAtom).includes(id) || sessionsOf().includes(id);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(0);
  destroyMock.mockClear();
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: {} });
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(pendingSessionClosesAtom, []);
});

afterEach(() => {
  vi.runOnlyPendingTimers();
  vi.useRealTimers();
});

function closeS2() {
  appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
  appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
  appStore.set(softCloseSessionAction, "s2");
  return toastIdOf("s2");
}

describe("eager drop of a pending close when the session reappears", () => {
  it("drops it as soon as the session is added to the tab list", () => {
    const toastId = closeS2();

    appStore.set(sessionTabIdsAtom, (prev) => [...prev, "s2"]);

    expect(pendingIds()).not.toContain("s2");
    expect(sileoMock.dismiss).toHaveBeenCalledWith(toastId);
    vi.advanceTimersByTime(10_000);
    expect(destroyMock).not.toHaveBeenCalledWith("s2");
  });

  it("drops it as soon as the session lands in a pane", () => {
    const toastId = closeS2();

    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));

    expect(pendingIds()).not.toContain("s2");
    expect(sileoMock.dismiss).toHaveBeenCalledWith(toastId);
    vi.advanceTimersByTime(10_000);
    expect(destroyMock).not.toHaveBeenCalledWith("s2");
  });

  it("keeps the pending close of a session that stays closed", () => {
    closeS2();

    appStore.set(sessionTabIdsAtom, (prev) => [...prev]);

    expect(pendingIds()).toContain("s2");
  });
});

describe("eager drop through the real open paths", () => {
  it("openSessionAction with focused placement drops the pending close", () => {
    const toastId = closeS2();
    expect(sessionsOf()).toEqual(["s1"]);

    appStore.set(openSessionAction, { sessionId: "s2", placement: "focused", capacity: CAPACITY });

    expect(pendingIds()).not.toContain("s2");
    expect(sileoMock.dismiss).toHaveBeenCalledWith(toastId);
    vi.advanceTimersByTime(10_000);
    expect(destroyMock).not.toHaveBeenCalledWith("s2");
  });

  it("openInNewPaneAction drops the pending close without a tab-list change", () => {
    const toastId = closeS2();
    expect(appStore.get(sessionTabIdsAtom)).not.toContain("s2");

    appStore.set(openInNewPaneAction, { sessionId: "s2", capacity: CAPACITY });

    expect(sessionsOf()).toContain("s2");
    expect(pendingIds()).not.toContain("s2");
    expect(sileoMock.dismiss).toHaveBeenCalledWith(toastId);
    vi.advanceTimersByTime(10_000);
    expect(destroyMock).not.toHaveBeenCalledWith("s2");
  });
});

describe("reopen-last after a session was reopened by another path", () => {
  it("skips the reopened session and restores the earlier close", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(softCloseSessionAction, "s1");
    appStore.set(softCloseSessionAction, "s2");
    expect(pendingIds()).toEqual(["s1", "s2"]);

    appStore.set(sessionTabIdsAtom, (prev) => [...prev, "s2"]);
    appStore.set(undoSessionCloseAction);

    expect(appStore.get(sessionTabIdsAtom)).toContain("s1");
    expect(pendingIds()).not.toContain("s1");
  });
});

describe("closing a session again while its first close is still pending", () => {
  it("replaces the pending close and restarts the TTL from the second close", () => {
    appStore.set(paneLayoutAtom, layout(["s0", "s1"], 1));
    appStore.set(sessionTabIdsAtom, ["s0", "s1"]);
    appStore.set(softCloseSessionAction, "s1");
    const firstToast = toastIdOf("s1");

    vi.advanceTimersByTime(1_000);
    appStore.set(sessionTabIdsAtom, (prev) => [...prev, "s1"]);
    vi.advanceTimersByTime(1_000);
    appStore.set(softCloseSessionAction, "s1");

    expect(pendingIds().filter((id) => id === "s1")).toHaveLength(1);
    expect(sileoMock.dismiss).toHaveBeenCalledWith(firstToast);

    vi.advanceTimersByTime(3_000);
    expect(destroyMock).not.toHaveBeenCalled();

    vi.advanceTimersByTime(2_001);
    expect(destroyMock).toHaveBeenCalledTimes(1);
    expect(destroyMock).toHaveBeenCalledWith("s1");
  });
});

describe("undo toast label", () => {
  const undoTitle = () => {
    const calls = sileoMock.action.mock.calls;
    const opts = calls[calls.length - 1][0] as { button: { title: string } };
    return opts.button.title;
  };

  it("shows the default reopen-tab shortcut", () => {
    closeS2();

    expect(undoTitle()).toBe("Undo (Ctrl+Shift+T)");
  });

  it("shows the user's remapped reopen-tab shortcut", () => {
    appStore.set(configAtom, {
      ...appStore.get(configAtom),
      keymap_overrides: { "reopen-tab": "ctrl+alt+u" },
    });

    closeS2();

    expect(undoTitle()).toBe("Undo (Ctrl+Alt+U)");
  });
});

type Step = "close" | "reopenTab" | "reopenPane" | "undo" | "tick";

const SCRIPTS: Step[][] = [
  ["close", "reopenTab", "tick", "tick", "tick", "tick", "tick", "tick"],
  ["close", "reopenPane", "tick", "close", "tick", "tick"],
  ["close", "tick", "tick", "reopenTab", "undo", "tick", "tick", "tick"],
  ["close", "undo", "tick", "close", "tick", "reopenPane", "tick", "tick"],
  ["close", "tick", "close", "tick", "reopenTab", "close", "tick"],
  ["close", "reopenPane", "reopenTab", "undo", "close", "undo", "tick", "tick"],
];

describe("pending-close invariants over scripted interleavings", () => {
  it.each(SCRIPTS.map((s) => [s.join(" > "), s] as const))("%s", (_name, script) => {
    appStore.set(paneLayoutAtom, layout(["s0", "s1"], 1));
    appStore.set(sessionTabIdsAtom, ["s0", "s1"]);

    let deadline: number | null = null;
    let wasOpenAtDeadline: boolean | null = null;
    const checkDeadline = () => {
      if (deadline !== null && wasOpenAtDeadline === null && Date.now() >= deadline) {
        wasOpenAtDeadline = isOpen("s1");
      }
    };

    for (const step of script) {
      if (step === "close") {
        if (!appStore.get(sessionTabIdsAtom).includes("s1")) {
          appStore.set(sessionTabIdsAtom, (prev) => [...prev, "s1"]);
        }
        appStore.set(softCloseSessionAction, "s1");
        deadline = Date.now() + TTL_MS;
        wasOpenAtDeadline = null;
      } else if (step === "reopenTab") {
        appStore.set(sessionTabIdsAtom, (prev) => (prev.includes("s1") ? prev : [...prev, "s1"]));
      } else if (step === "reopenPane") {
        appStore.set(openInNewPaneAction, { sessionId: "s1", capacity: CAPACITY });
      } else if (step === "undo") {
        appStore.set(undoSessionCloseAction, "s1");
      } else {
        vi.advanceTimersByTime(1_000);
        checkDeadline();
      }
      expect(pendingIds().filter((id) => id === "s1").length).toBeLessThanOrEqual(1);
    }
    vi.advanceTimersByTime(10_000);

    const destroyed = destroyMock.mock.calls.some(([id]) => id === "s1");
    if (destroyed) expect(wasOpenAtDeadline).not.toBe(true);
    if (isOpen("s1")) expect(destroyed).toBe(false);
  });
});
