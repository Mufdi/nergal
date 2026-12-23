// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const destroyMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: destroyMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { fakeToast, pressToastAction, resetFakeToast } from "@/test/fakeToast";
import { appStore } from "./jotaiStore";
import { deleteSessionWithGraceAction, deleteWorkspaceWithGraceAction } from "./pendingDeletes";
import { softCloseSessionAction } from "./sessionTabs";
import { activeSessionIdAtom, sessionTabIdsAtom, workspacesAtom, type Session, type Workspace } from "./workspace";

let seq = 0;
let session: Session;
let workspace: Workspace;

const tick = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const liveTitles = () => fakeToast.live.map((toast) => toast.message);
const invoked = (command: string) => invokeMock.mock.calls.filter(([cmd]) => cmd === command).length;

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  invokeMock.mockResolvedValue([]);
  destroyMock.mockClear();
  resetFakeToast();
  seq += 1;
  session = {
    id: `review-s${seq}`,
    name: "alpha",
    workspace_id: `review-w${seq}`,
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  };
  workspace = { id: `review-w${seq}`, name: "alpha", repo_path: "/repo", sessions: [session], created_at: 1, is_git: true };
  appStore.set(workspacesAtom, [workspace]);
  appStore.set(sessionTabIdsAtom, [session.id]);
  appStore.set(activeSessionIdAtom, session.id);
});

afterEach(async () => {
  await tick(10_000);
  vi.useRealTimers();
});

describe("An Undo toast lasts exactly as long as its action", () => {
  it.each([
    { target: "session", title: "Session deleted", remove: () => appStore.set(deleteSessionWithGraceAction, session) },
    { target: "workspace", title: "Workspace removed", remove: () => appStore.set(deleteWorkspaceWithGraceAction, workspace) },
  ])("Deleting a closed session leaves one Undo: $target", async ({ title, remove }) => {
    appStore.set(softCloseSessionAction, session.id);
    await tick(1000);

    remove();
    expect(liveTitles()).toEqual([title]);

    await tick(6000);
    expect(liveTitles()).toEqual([title]);
    pressToastAction(fakeToast.live[0].id);
    await tick(10_000);

    expect(destroyMock).toHaveBeenCalledTimes(0);
    expect(invoked("delete_session") + invoked("delete_workspace")).toBe(0);
    expect(appStore.get(workspacesAtom).map((w) => [w.id, w.sessions.map((s) => s.id)])).toEqual([
      [workspace.id, [session.id]],
    ]);
  });
});
