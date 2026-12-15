import { beforeEach, describe, expect, it, vi } from "vitest";
import { atom } from "jotai";

const { transitionMock } = vi.hoisted(() => ({ transitionMock: vi.fn() }));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));
vi.mock("@/stores/git", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/stores/git")>()),
  transitionAfterCleanupAction: atom(null, (_get, _set, params: unknown) => {
    transitionMock(params);
  }),
}));

import { ctlHandlers } from "@/lib/ctl/handlers";

describe("session.removed", () => {
  beforeEach(() => transitionMock.mockClear());

  it("calls transitionAfterCleanupAction with the session and workspace ids", async () => {
    const handler = ctlHandlers["session.removed"];
    expect(typeof handler).toBe("function");
    await handler({ session_id: "S1", workspace_id: "W1" });
    expect(transitionMock).toHaveBeenCalledWith({
      deletedSessionId: "S1",
      workspaceId: "W1",
      warnings: [],
      archivedPlansPath: null,
    });
  });
});
