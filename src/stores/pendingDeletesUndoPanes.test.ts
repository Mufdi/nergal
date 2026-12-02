import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const sileoMock = vi.hoisted(() => ({
  action: vi.fn((_opts: { button: { onClick: () => void } }) => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { deleteSessionWithGraceAction } from "./pendingDeletes";
import {
  activeSessionIdAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "./workspace";

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

function session(id: string): Session {
  return {
    id,
    name: id,
    workspace_id: "du-w",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 100,
    updated_at: 100,
  };
}

const s1 = session("du-s1");
const s2 = session("du-s2");
const workspace: Workspace = {
  id: "du-w",
  name: "du-w",
  repo_path: "/du-w",
  sessions: [s1, s2],
  created_at: 1,
  is_git: true,
};

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const pressUndo = () => sileoMock.action.mock.calls[0][0].button.onClick();

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(workspacesAtom, [workspace]);
  appStore.set(sessionTabIdsAtom, ["du-s1", "du-s2"]);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("undo of a delete with grace", () => {
  it("restores the focused pane session at its index and keeps the other pane", () => {
    appStore.set(paneLayoutAtom, layout(["du-s1", "du-s2"], 1));
    appStore.set(deleteSessionWithGraceAction, s2);
    expect(sessionsOf()).toEqual(["du-s1"]);

    pressUndo();

    expect(sessionsOf()).toEqual(["du-s1", "du-s2"]);
    expect(appStore.get(paneLayoutAtom).focusedIndex).toBe(1);
    expect(appStore.get(activeSessionIdAtom)).toBe("du-s2");
  });

  it("restores a session of a pane that was not focused without taking the focus", () => {
    appStore.set(paneLayoutAtom, layout(["du-s1", "du-s2"], 1));
    appStore.set(deleteSessionWithGraceAction, s1);
    expect(sessionsOf()).toEqual(["du-s2"]);

    pressUndo();

    expect(sessionsOf()).toEqual(["du-s1", "du-s2"]);
    expect(appStore.get(activeSessionIdAtom)).toBe("du-s2");
  });

  it("activates the session again with one pane as today", () => {
    appStore.set(paneLayoutAtom, layout(["du-s2"]));
    appStore.set(deleteSessionWithGraceAction, s2);
    expect(sessionsOf()).toEqual([null]);

    pressUndo();

    expect(sessionsOf()).toEqual(["du-s2"]);
    expect(appStore.get(activeSessionIdAtom)).toBe("du-s2");
  });
});
