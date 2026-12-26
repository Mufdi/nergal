import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { workspacesAtom, type Workspace } from "@/stores/workspace";

const workspace = (id: string): Workspace => ({
  id,
  name: id,
  repo_path: "/repo",
  sessions: [],
  created_at: 1,
  is_git: true,
});

describe("ui.workspace-delete", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invokeMock.mockReset();
    invokeMock.mockResolvedValue([]);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  async function acceptedSentFor(id: string, args: Record<string, unknown>) {
    appStore.set(workspacesAtom, [workspace(id)]);
    await ctlHandlers["ui.workspace-delete"]({ workspace_id: id, ...args });
    await vi.advanceTimersByTimeAsync(7_000);
    return invokeMock.mock.calls.filter(([command]) => command === "delete_workspace").map(([, sent]) => sent);
  }

  it("Allow accepts only the worktrees the dialog named", async () => {
    const sent = await acceptedSentFor("ctl-1", { accepted_loss_session_ids: ["S1"] });

    expect(sent).toEqual([{ workspaceId: "ctl-1", acceptedLossSessionIds: ["S1"] }]);
  });
});
