import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import { appStore } from "./jotaiStore";
import { deleteWorkspaceWithGraceAction } from "./pendingDeletes";
import { workspacesAtom, type Workspace } from "./workspace";
import { fakeToast, pressToastAction, resetFakeToast } from "@/test/fakeToast";

const workspace = (id: string): Workspace => ({
  id,
  name: id,
  repo_path: `/${id}`,
  sessions: [],
  created_at: 1,
  is_git: true,
});

const first = workspace("uw-first");
const second = workspace("uw-second");
const listed = () => appStore.get(workspacesAtom).map((w) => w.id);

describe("a rejected delete while another workspace is in its Undo window", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
    resetFakeToast();
    appStore.set(workspacesAtom, [first, second]);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("the workspace in its Undo window does not come back to the sidebar", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "delete_workspace") {
        return Promise.reject({ message: "Workspace kept: docs: uncommitted changes", notices: [] });
      }
      if (cmd === "get_workspaces") return [first, second];
      throw new Error(`unexpected ${cmd}`);
    });
    appStore.set(deleteWorkspaceWithGraceAction, first);
    await vi.advanceTimersByTimeAsync(3_000);
    appStore.set(deleteWorkspaceWithGraceAction, second);

    await vi.advanceTimersByTimeAsync(4_000);

    expect(listed()).toEqual(["uw-first"]);
    const undo = fakeToast.live.filter((toast) => toast.message === "Workspace removed").slice(-1)[0];
    pressToastAction(undo.id);
    expect(listed()).toEqual(["uw-first", "uw-second"]);
  });
});
