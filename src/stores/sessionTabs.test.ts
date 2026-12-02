import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import {
  pendingSessionClosesAtom,
  softCloseSessionAction,
  undoSessionCloseAction,
} from "./sessionTabs";
import { activeSessionIdAtom, paneLayoutAtom, sessionTabIdsAtom } from "./workspace";

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

function shellLayout(specs: (string | null)[], focusedIndex: number): PaneLayout {
  return {
    panes: specs.map((spec, i) => {
      const base = { id: `pane-${i}`, size: 100 / specs.length };
      return spec !== null && spec.startsWith("shell:")
        ? { ...base, sessionId: null, shellId: spec.slice(6) }
        : { ...base, sessionId: spec };
    }),
    focusedIndex,
    nextPaneId: specs.length,
  };
}

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const focusedIndex = () => appStore.get(paneLayoutAtom).focusedIndex;

beforeEach(() => {
  vi.useFakeTimers();
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(pendingSessionClosesAtom, []);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("soft close of a pane session", () => {
  it("closes the pane and pulls no other tab into the layout", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3"]);

    appStore.set(softCloseSessionAction, "s2");

    expect(sessionsOf()).toEqual(["s1"]);
    expect(focusedIndex()).toBe(0);
    expect(appStore.get(activeSessionIdAtom)).toBe("s1");
    expect(appStore.get(sessionTabIdsAtom)).toEqual(["s1", "s3"]);
  });

  it("keeps today's rightmost-tab fallback with one pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3"]);

    appStore.set(softCloseSessionAction, "s1");

    expect(sessionsOf()).toEqual(["s3"]);
  });
});

describe("undo of a soft close in a multi-pane layout", () => {
  it("reopens the pane at its old index with its focus", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(softCloseSessionAction, "s2");
    expect(sessionsOf()).toEqual(["s1"]);

    appStore.set(undoSessionCloseAction);

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
    expect(appStore.get(sessionTabIdsAtom)).toEqual(["s1", "s2"]);
  });

  it("adds no pane for a session that is already back in a pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(softCloseSessionAction, "s2");
    expect(sessionsOf()).toEqual(["s1"]);
    appStore.set(activeSessionIdAtom, "s2");
    expect(sessionsOf()).toEqual(["s2"]);

    appStore.set(undoSessionCloseAction, "s2");

    expect(sessionsOf()).toEqual(["s2"]);
  });

  it("fills the single empty pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(softCloseSessionAction, "s2");
    appStore.set(softCloseSessionAction, "s1");
    expect(sessionsOf()).toEqual([null]);

    appStore.set(undoSessionCloseAction, "s2");

    expect(sessionsOf()).toEqual(["s2"]);
  });
});

describe("soft close and undo beside a shell pane", () => {
  it("soft close acts as with one pane", () => {
    appStore.set(paneLayoutAtom, shellLayout(["s1", "shell:x1"], 0));
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3"]);

    appStore.set(softCloseSessionAction, "s1");

    expect(sessionsOf()).toEqual(["s3", null]);
    expect(appStore.get(paneLayoutAtom).panes[1].shellId).toBe("x1");
  });

  it("undo re-activates the session in the empty session pane", () => {
    appStore.set(paneLayoutAtom, shellLayout(["s1", "shell:x1"], 0));
    appStore.set(sessionTabIdsAtom, ["s1"]);
    appStore.set(softCloseSessionAction, "s1");
    expect(sessionsOf()).toEqual([null, null]);

    appStore.set(undoSessionCloseAction, "s1");

    expect(sessionsOf()).toEqual(["s1", null]);
    expect(appStore.get(paneLayoutAtom).panes[1].shellId).toBe("x1");
  });
});
