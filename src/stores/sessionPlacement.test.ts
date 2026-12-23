import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { addAndPlaceSessionAction, moveSessionToTabAction, openSessionAction } from "./sessionPlacement";
import {
  freshSessionsAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "./workspace";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

function makeSession(id: string): Session {
  return {
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  };
}

const workspace = (sessions: Session[]) =>
  ({ id: "w1", name: "w1", repo_path: "repo", sessions, created_at: 1, is_git: true }) as Workspace;

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const focusedIndex = () => appStore.get(paneLayoutAtom).focusedIndex;

beforeEach(() => {
  resetFakeToast();
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(workspacesAtom, [workspace([])]);
  appStore.set(freshSessionsAtom, new Set());
});

describe("openSessionAction", () => {
  it("a plain click opens in the focused pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(openSessionAction, { sessionId: "s3", placement: "focused", capacity: 2 });
    expect(sessionsOf()).toEqual(["s3", "s2"]);
    expect(focusedIndex()).toBe(0);
  });

  it("Ctrl+click opens beside", () => {
    appStore.set(paneLayoutAtom, layout(["s1"], 0));
    appStore.set(openSessionAction, { sessionId: "s2", placement: "beside", capacity: 2 });
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("Ctrl+click on a pane session focuses its pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(openSessionAction, { sessionId: "s2", placement: "beside", capacity: 2 });
    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("Ctrl+click with no room reports no-room and keeps the layout", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    const result = appStore.set(openSessionAction, { sessionId: "s3", placement: "beside", capacity: 2 });
    expect(result).toBe("no-room");
    expect(sessionsOf()).toEqual(["s1", "s2"]);
  });
});

describe("addAndPlaceSessionAction", () => {
  it("Enter creates in the focused pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(addAndPlaceSessionAction, { session: makeSession("s9"), placement: "focused", capacity: 2 });
    expect(sessionsOf()).toEqual(["s9", "s2"]);
    expect(focusedIndex()).toBe(0);
    expect(appStore.get(workspacesAtom)[0].sessions.map((s) => s.id)).toEqual(["s9"]);
  });

  it("Ctrl+Enter creates beside and marks the session fresh", () => {
    appStore.set(paneLayoutAtom, layout(["s1"], 0));
    appStore.set(addAndPlaceSessionAction, { session: makeSession("s9"), placement: "beside", capacity: 2 });
    expect(sessionsOf()).toEqual(["s1", "s9"]);
    expect(focusedIndex()).toBe(1);
    expect(appStore.get(freshSessionsAtom).has("s9")).toBe(true);
    expect(fakeToast.raised.filter((toast) => toast.type === "info" && !toast.action)).toHaveLength(0);
  });

  it("Ctrl+Enter creation without room falls back to the focused pane with one toast", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(addAndPlaceSessionAction, { session: makeSession("s9"), placement: "beside", capacity: 2 });
    expect(sessionsOf()).toEqual(["s1", "s9"]);
    expect(focusedIndex()).toBe(1);
    expect(fakeToast.raised.filter((toast) => toast.type === "info" && !toast.action)).toHaveLength(1);
    expect(fakeToast.raised).toContainEqual(
      expect.objectContaining({
        type: "info",
        message: "No room for another pane",
        description: "Opened in the focused pane. Each pane needs at least 60 columns.",
      }),
    );
  });
});

describe("moveSessionToTabAction", () => {
  it("closes the pane and keeps the TopBar tab", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(moveSessionToTabAction, "s2");
    expect(sessionsOf()).toEqual(["s1"]);
    expect(focusedIndex()).toBe(0);
    expect(appStore.get(sessionTabIdsAtom)).toEqual(["s1", "s2"]);
  });

  it("does nothing for a session in no pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(moveSessionToTabAction, "s3");
    expect(sessionsOf()).toEqual(["s1", "s2"]);
  });

  it("does nothing for the only pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1"], 0));
    appStore.set(moveSessionToTabAction, "s1");
    expect(sessionsOf()).toEqual(["s1"]);
  });
});
