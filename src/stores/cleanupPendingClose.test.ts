// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const destroyMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: destroyMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { transitionAfterCleanupAction } from "./git";
import { appStore } from "./jotaiStore";
import { softCloseSessionAction } from "./sessionTabs";
import {
  activeSessionIdAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "./workspace";

let seq = 0;
let session: Session;

const tick = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const undoOffers = () => fakeToast.live.filter((toast) => toast.action?.label.startsWith("Undo"));
const cleanUp = () =>
  appStore.set(transitionAfterCleanupAction, {
    deletedSessionId: session.id,
    workspaceId: session.workspace_id,
    warnings: [],
  });

beforeEach(() => {
  vi.useFakeTimers();
  destroyMock.mockClear();
  resetFakeToast();
  seq += 1;
  session = {
    id: `merged-s${seq}`,
    name: "alpha",
    workspace_id: `merged-w${seq}`,
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  };
  const workspace: Workspace = {
    id: session.workspace_id,
    name: "w",
    repo_path: "/repo",
    sessions: [session],
    created_at: 1,
    is_git: true,
  };
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (command: string) =>
    command === "get_workspaces" ? [{ ...workspace, sessions: [] }] : [],
  );
  appStore.set(workspacesAtom, [workspace]);
  appStore.set(sessionTabIdsAtom, [session.id]);
  appStore.set(activeSessionIdAtom, session.id);
});

afterEach(async () => {
  await tick(10_000);
  vi.useRealTimers();
});

describe("An Undo toast lasts exactly as long as its action", () => {
  it("Cleaning up a closed session ends its close", async () => {
    appStore.set(softCloseSessionAction, session.id);
    await tick(1000);

    await cleanUp();
    expect(undoOffers()).toEqual([]);
    await tick(5000);

    expect(undoOffers()).toEqual([]);
    expect(destroyMock.mock.calls).toEqual([[session.id]]);
    expect(appStore.get(sessionTabIdsAtom)).not.toContain(session.id);
    expect(appStore.get(paneLayoutAtom).panes.map((pane) => pane.sessionId)).not.toContain(session.id);
  });

  it("never destroys the terminal of an open session twice on cleanup", async () => {
    await cleanUp();
    await tick(10_000);

    expect(destroyMock.mock.calls.length).toBeLessThanOrEqual(1);
    expect(appStore.get(sessionTabIdsAtom)).not.toContain(session.id);
    expect(undoOffers()).toEqual([]);
  });
});
