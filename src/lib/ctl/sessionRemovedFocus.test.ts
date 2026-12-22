import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: sileoMock }));

import { ctlHandlers } from "@/lib/ctl/handlers";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom, type Session, type Workspace } from "@/stores/workspace";

function session(id: string, updatedAt: number): Session {
  return {
    id,
    name: id,
    workspace_id: "sr-w",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: updatedAt,
  };
}

const remaining: Workspace = {
  id: "sr-w",
  name: "w",
  repo_path: "/w",
  sessions: [session("sr-s1", 5), session("sr-s3", 9)],
  created_at: 1,
  is_git: true,
};

const successCall = () => sileoMock.success.mock.calls[0]?.[0] as { description: string };

describe("session.removed", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockResolvedValue([remaining]);
    Object.values(sileoMock).forEach((fn) => fn.mockClear());
  });

  it("does not move the focus when the removed session was not the focused one", async () => {
    appStore.set(activeSessionIdAtom, "sr-s3");

    await ctlHandlers["session.removed"]({ session_id: "sr-s2", workspace_id: "sr-w" });

    expect(appStore.get(activeSessionIdAtom)).toBe("sr-s3");
  });

  it("moves the focus away from the removed session when it was the focused one", async () => {
    appStore.set(activeSessionIdAtom, "sr-s2");

    await ctlHandlers["session.removed"]({ session_id: "sr-s2", workspace_id: "sr-w" });

    expect(appStore.get(activeSessionIdAtom)).toBe("sr-s3");
  });

  it("shows the archived plans path and the warnings of the cleanup", async () => {
    appStore.set(activeSessionIdAtom, "sr-s3");

    await ctlHandlers["session.removed"]({
      session_id: "sr-s2",
      workspace_id: "sr-w",
      warnings: ["w1"],
      archived_plans_path: "plans-archive",
    });

    expect(successCall().description).toBe("Session removed. Plans archived to plans-archive (1 warning)");
  });
});
