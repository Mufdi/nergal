import { beforeEach, describe, expect, it, vi } from "vitest";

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

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { transitionAfterCleanupAction } from "./git";
import {
  activeSessionIdAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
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

function session(id: string, updatedAt: number): Session {
  return {
    id,
    name: id,
    workspace_id: "gc-w",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: updatedAt,
  };
}

function workspaceWith(sessions: Session[]): Workspace {
  return { id: "gc-w", name: "w", repo_path: "/w", sessions, created_at: 1, is_git: true };
}

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const successCall = () => sileoMock.success.mock.calls[0]?.[0] as { title: string; description: string };

beforeEach(() => {
  invokeMock.mockReset();
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
});

describe("cleanup after a delete with two panes", () => {
  it("removes the deleted pane session and activates no other session", async () => {
    const remaining = workspaceWith([session("gc-s1", 5), session("gc-s4", 9)]);
    invokeMock.mockResolvedValue([remaining]);
    appStore.set(paneLayoutAtom, layout(["gc-s1", "gc-s2"], 0));
    appStore.set(sessionTabIdsAtom, ["gc-s1", "gc-s2"]);

    await appStore.set(transitionAfterCleanupAction, {
      deletedSessionId: "gc-s2",
      workspaceId: "gc-w",
      warnings: [],
    });

    expect(sessionsOf()).toEqual(["gc-s1"]);
    expect(sessionsOf()).not.toContain("gc-s4");
  });

  it("does not switch sessions when the deleted session was in no pane", async () => {
    const remaining = workspaceWith([session("gc-s1", 5), session("gc-s2", 6), session("gc-s4", 9)]);
    invokeMock.mockResolvedValue([remaining]);
    appStore.set(paneLayoutAtom, layout(["gc-s1", "gc-s2"], 0));

    await appStore.set(transitionAfterCleanupAction, {
      deletedSessionId: "gc-s5",
      workspaceId: "gc-w",
      warnings: [],
    });

    expect(sessionsOf()).toEqual(["gc-s1", "gc-s2"]);
    expect(appStore.get(paneLayoutAtom).focusedIndex).toBe(0);
    expect(successCall().title).toBe("Session cleaned up");
    expect(successCall().description.startsWith("Session removed.")).toBe(true);
  });

  it("keeps the archive and warning suffixes after the new description", async () => {
    invokeMock.mockResolvedValue([workspaceWith([session("gc-s1", 5), session("gc-s2", 6)])]);
    appStore.set(paneLayoutAtom, layout(["gc-s1", "gc-s2"], 0));

    await appStore.set(transitionAfterCleanupAction, {
      deletedSessionId: "gc-s5",
      workspaceId: "gc-w",
      warnings: ["w"],
      archivedPlansPath: "plans-archive",
    });

    expect(successCall().description).toBe("Session removed. Plans archived to plans-archive (1 warning)");
  });
});

describe("cleanup after a delete with one pane", () => {
  it("keeps today's switch and copy", async () => {
    invokeMock.mockResolvedValue([workspaceWith([session("gc-s1", 5), session("gc-s4", 9)])]);
    appStore.set(paneLayoutAtom, layout(["gc-s2"]));

    await appStore.set(transitionAfterCleanupAction, {
      deletedSessionId: "gc-s2",
      workspaceId: "gc-w",
      warnings: [],
    });

    expect(appStore.get(activeSessionIdAtom)).toBe("gc-s4");
    expect(successCall().description).toBe('Switched to "gc-s4".');
  });
});

describe("cleanup after a delete beside a shell pane", () => {
  it("takes the one-pane branch with a session and a shell", async () => {
    invokeMock.mockResolvedValue([workspaceWith([session("gc-s1", 5), session("gc-s4", 9)])]);
    appStore.set(paneLayoutAtom, shellLayout(["gc-s1", "shell:x1"], 0));

    await appStore.set(transitionAfterCleanupAction, {
      deletedSessionId: "gc-s1",
      workspaceId: "gc-w",
      warnings: [],
    });

    const panes = appStore.get(paneLayoutAtom).panes;
    expect(panes.map((p) => p.sessionId)).toEqual(["gc-s4", null]);
    expect(panes[1].shellId).toBe("x1");
    expect(successCall().description).toBe('Switched to "gc-s4".');
  });
});
