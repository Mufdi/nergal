import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { appStore } from "./jotaiStore";
import { approveWorktreeRequest, type WorktreeRequestView } from "./worktreeGate";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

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
  const toast = fakeToast.raised.find((raised) => raised.type === "success");
  return (toast?.description as string | undefined) ?? "";
}

beforeEach(() => {
  invokeMock.mockReset();
  resetFakeToast();
});

describe("approveWorktreeRequest toast for a resumed session", () => {
  it.each(["codex", "claude-code"])("tells the user a %s message waits only for readiness", async (agent) => {
    approvesWith(agent);

    await approveWorktreeRequest(appStore, resumeRequest());

    expect(fakeToast.raised.filter((toast) => toast.type === "success" && !toast.action)).toHaveLength(1);
    expect(successDescription()).toBe(
      "Session revived — the relayed message is delivered once its agent is ready.",
    );
  });
});
