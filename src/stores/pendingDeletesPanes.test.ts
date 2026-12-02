import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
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
import { deleteSessionWithGraceAction, deleteWorkspaceWithGraceAction } from "./pendingDeletes";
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

function session(id: string, workspaceId: string): Session {
  return {
    id,
    name: id,
    workspace_id: workspaceId,
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 100,
    updated_at: 100,
  };
}

function workspace(id: string, sessions: Session[]): Workspace {
  return { id, name: id, repo_path: `/${id}`, sessions, created_at: 1, is_git: true };
}

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);

const s1 = session("pp-s1", "pp-w");
const s2 = session("pp-s2", "pp-w");
const a1 = session("pp-a1", "pp-A");
const b1 = session("pp-b1", "pp-B");

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(paneLayoutAtom, layout([null]));
});

afterEach(() => {
  vi.useRealTimers();
});

describe("delete of a session in a pane", () => {
  beforeEach(() => {
    appStore.set(workspacesAtom, [workspace("pp-w", [s1, s2])]);
    appStore.set(sessionTabIdsAtom, ["pp-s1", "pp-s2"]);
  });

  it("keeps the other pane when the focused pane session is deleted", () => {
    appStore.set(paneLayoutAtom, layout(["pp-s1", "pp-s2"], 1));

    appStore.set(deleteSessionWithGraceAction, s2);

    expect(sessionsOf()).toEqual(["pp-s1"]);
    expect(appStore.get(activeSessionIdAtom)).toBe("pp-s1");
  });

  it("clears the only pane as today", () => {
    appStore.set(paneLayoutAtom, layout(["pp-s2"]));

    appStore.set(deleteSessionWithGraceAction, s2);

    expect(sessionsOf()).toEqual([null]);
    expect(appStore.get(activeSessionIdAtom)).toBeNull();
  });
});

describe("delete of a workspace with pane sessions", () => {
  beforeEach(() => {
    appStore.set(workspacesAtom, [workspace("pp-A", [a1]), workspace("pp-B", [b1])]);
    appStore.set(sessionTabIdsAtom, ["pp-a1", "pp-b1"]);
  });

  it("keeps the panes of other workspaces", () => {
    appStore.set(paneLayoutAtom, layout(["pp-a1", "pp-b1"], 0));

    appStore.set(deleteWorkspaceWithGraceAction, workspace("pp-A", [a1]));

    expect(sessionsOf()).toEqual(["pp-b1"]);
    expect(appStore.get(activeSessionIdAtom)).toBe("pp-b1");
  });

  it("clears the only pane as today", () => {
    appStore.set(paneLayoutAtom, layout(["pp-a1"]));

    appStore.set(deleteWorkspaceWithGraceAction, workspace("pp-A", [a1]));

    expect(sessionsOf()).toEqual([null]);
    expect(appStore.get(activeSessionIdAtom)).toBeNull();
  });
});

describe("delete of a session beside a shell pane", () => {
  it("records no pane slot, so undo re-activates the session", () => {
    appStore.set(workspacesAtom, [workspace("pp-w", [s1, s2])]);
    appStore.set(sessionTabIdsAtom, ["pp-s1", "pp-s2"]);
    appStore.set(paneLayoutAtom, shellLayout(["pp-s1", "shell:x1"], 1));

    appStore.set(deleteSessionWithGraceAction, s1);
    expect(sessionsOf()).toEqual([null, null]);
    const toast = sileoMock.action.mock.calls[0] as unknown as [{ button: { onClick: () => void } }];
    toast[0].button.onClick();

    expect(sessionsOf()).toEqual(["pp-s1", null]);
    expect(appStore.get(paneLayoutAtom).focusedIndex).toBe(0);
  });
});
