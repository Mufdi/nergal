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

import { appStore } from "./jotaiStore";
import { approveWorktreeRequest, type WorktreeRequestView } from "./worktreeGate";

function resumeRequest(): WorktreeRequestView {
  return {
    id: "req-1",
    kind: { type: "resume", target_session_id: "s-1" },
    requesting_session: "requester",
    workspace_id: "w-1",
    repo_path: "/repo",
    branch_name: null,
    prompt: "revisa el PR",
    agent: null,
    permission_preset: null,
    startup_command: null,
    allow_skip_in_cycle: false,
    created_at: 0,
    timeout_secs: 60,
    resources: { worktree_count: 0, free_disk_bytes: 0, soft_cap: 10, over_soft_cap: false },
  };
}

function approvesWith(agentId: string) {
  invokeMock.mockImplementation(async (cmd: string) =>
    cmd === "approve_worktree_request"
      ? { id: "s-1", name: "the-session", workspace_id: "w-1", agent_id: agentId }
      : [],
  );
}

function successDescription(): string {
  const calls = sileoMock.success.mock.calls as unknown as Array<[{ description?: string }]>;
  return calls[0][0].description ?? "";
}

beforeEach(() => {
  invokeMock.mockReset();
  sileoMock.success.mockClear();
});

describe("approveWorktreeRequest toast for a resumed session", () => {
  it("tells the user a Codex message arrives after the first completed turn", async () => {
    approvesWith("codex");

    await approveWorktreeRequest(appStore, resumeRequest());

    expect(sileoMock.success).toHaveBeenCalledTimes(1);
    expect(successDescription()).toContain("first completed turn");
  });

  it("keeps today's text for a Claude Code resume", async () => {
    approvesWith("claude-code");

    await approveWorktreeRequest(appStore, resumeRequest());

    expect(successDescription()).toBe(
      "Session revived — the relayed message is queued as its next turn.",
    );
  });
});
