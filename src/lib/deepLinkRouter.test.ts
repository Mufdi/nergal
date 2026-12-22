import { describe, it, expect, vi, beforeEach } from "vitest";

const invokeMock = vi.fn();
vi.mock("@/lib/tauri", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invokeMock(cmd, args),
  // Pulled in transitively via @/stores/workspace -> shortcuts -> quake,
  // which calls listen() at module scope to watch PTY exit events.
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "pty") => `${prefix}-test`,
}));

import { dispatchDeepLink } from "@/lib/deepLinkRouter";
import { getActiveConfirm, resolveConfirm } from "@/lib/confirm";
import { appStore } from "@/stores/jotaiStore";
import {
  workspacesAtom,
  activeSessionIdAtom,
  freshSessionsAtom,
  expandedWorkspaceIdsAtom,
  type Workspace,
  type Session,
} from "@/stores/workspace";

function makeWorkspace(repoPath: string, id = "ws1"): Workspace {
  return {
    id,
    name: repoPath.split("/").pop() ?? id,
    repo_path: repoPath,
    sessions: [],
    created_at: 0,
    is_git: true,
  };
}

function makeSession(workspaceId: string, id = "s1"): Session {
  return {
    id,
    name: "s",
    workspace_id: workspaceId,
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: 0,
  };
}

/// Waits for the router's async chain to reach a pending confirm — the
/// gate must appear BEFORE any create_workspace/create_session/
/// queue_session_prompt call, so tests assert on this instead of guessing
/// a fixed number of microtask flushes.
async function waitForPendingConfirm() {
  await vi.waitFor(() => {
    if (!getActiveConfirm()) throw new Error("no pending confirm yet");
  });
  return getActiveConfirm()!;
}

async function waitForInvoke(cmd: string) {
  await vi.waitFor(() => {
    if (!invokeMock.mock.calls.some((c) => c[0] === cmd)) {
      throw new Error(`${cmd} not called yet`);
    }
  });
}

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    switch (cmd) {
      case "probe_workspace_path":
        return { is_dir: true, is_git_repo: true, resolved: args?.path };
      case "resolve_default_agent":
        return null;
      case "resolve_repo_root":
        return "/known/root";
      case "create_workspace":
        return makeWorkspace(args?.repoPath as string);
      case "create_session":
        return makeSession(args?.workspaceId as string);
      case "queue_session_prompt":
        return undefined;
      default:
        throw new Error(`unmocked invoke: ${cmd}`);
    }
  });
  appStore.set(workspacesAtom, []);
  appStore.set(activeSessionIdAtom, null);
  appStore.set(freshSessionsAtom, new Set());
  appStore.set(expandedWorkspaceIdsAtom, new Set());
  // Drain any confirm left pending by a previous test that threw before resolving.
  while (getActiveConfirm()) resolveConfirm(false);
});

describe("session/new", () => {
  it("shows a non-Enter-proceeding confirm before creating anything", async () => {
    dispatchDeepLink("nergal://session/new?cwd=/tmp/proj&prompt=hello");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    expect(pending.opts.body).toContain("/tmp/proj");
    expect(pending.opts.body).toContain("hello");
    resolveConfirm(false);
  });

  it("deep link with prompt is declined", async () => {
    dispatchDeepLink("nergal://session/new?cwd=/tmp/proj&prompt=hello");
    await waitForPendingConfirm();
    resolveConfirm(false);
    // Give the router's post-decline branch (return) a chance to run.
    await Promise.resolve();
    await Promise.resolve();

    const calls = invokeMock.mock.calls.map((c) => c[0]);
    expect(calls).not.toContain("create_workspace");
    expect(calls).not.toContain("create_session");
    expect(calls).not.toContain("queue_session_prompt");
  });

  it("deep link with prompt is confirmed: workspace, session and prompt in order, then the session is active", async () => {
    dispatchDeepLink("nergal://session/new?cwd=/tmp/proj&prompt=hello");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.body).toContain("/tmp/proj");
    expect(pending.opts.body).toContain("hello");
    resolveConfirm(true);
    await waitForInvoke("queue_session_prompt");
    await vi.waitFor(() => {
      if (appStore.get(activeSessionIdAtom) !== "s1") throw new Error("session not active yet");
    });

    const order = invokeMock.mock.calls
      .map((c) => c[0])
      .filter((cmd) => ["create_workspace", "create_session", "queue_session_prompt"].includes(cmd));
    expect(order).toEqual(["create_workspace", "create_session", "queue_session_prompt"]);
    expect(invokeMock.mock.calls.find((c) => c[0] === "queue_session_prompt")?.[1]).toMatchObject({
      prompt: "hello",
    });
  });

  it("non-git target is flagged", async () => {
    invokeMock.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "probe_workspace_path") {
        return { is_dir: true, is_git_repo: false, resolved: args?.path };
      }
      throw new Error(`unmocked invoke: ${cmd}`);
    });

    dispatchDeepLink("nergal://session/new?cwd=/tmp/plain&prompt=hello");
    const pending = await waitForPendingConfirm();

    expect(pending.opts.body).toContain("Not a git repository");
    expect(pending.opts.body).toContain("/tmp/plain");
    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
    resolveConfirm(false);
  });
});

describe("open-file", () => {
  it("open-file for an unknown path is gated: a decline creates nothing", async () => {
    dispatchDeepLink("nergal://open-file?path=/tmp/proj/src/main.rs");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    resolveConfirm(false);
    await Promise.resolve();
    await Promise.resolve();

    const calls = invokeMock.mock.calls.map((c) => c[0]);
    expect(calls).not.toContain("create_workspace");
    expect(calls).not.toContain("create_session");
  });

  it("a confirmed link creates the workspace and the session", async () => {
    dispatchDeepLink("nergal://open-file?path=/tmp/proj/src/main.rs");
    await waitForPendingConfirm();
    resolveConfirm(true);
    await waitForInvoke("create_session");

    const calls = invokeMock.mock.calls.map((c) => c[0]);
    expect(calls).toContain("create_workspace");
    expect(calls).toContain("create_session");
  });

  it("does not gate opening a file already inside a known workspace", async () => {
    const ws = { ...makeWorkspace("/tmp/known"), sessions: [makeSession("ws1")] };
    appStore.set(workspacesAtom, [ws]);
    appStore.set(activeSessionIdAtom, ws.sessions[0].id);

    dispatchDeepLink("nergal://open-file?path=/tmp/known/src/main.rs");
    await Promise.resolve();
    await Promise.resolve();

    expect(getActiveConfirm()).toBeNull();
    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
  });

  it("gates session creation in a known workspace that has no session yet", async () => {
    // A known workspace with zero sessions: opening a file there would create
    // AND activate a session (spawning the agent). That spawn must be gated
    // even though no workspace is created.
    const ws = { ...makeWorkspace("/tmp/known"), sessions: [] };
    appStore.set(workspacesAtom, [ws]);
    appStore.set(activeSessionIdAtom, null);

    dispatchDeepLink("nergal://open-file?path=/tmp/known/src/main.rs");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    resolveConfirm(false);
    await Promise.resolve();
    await Promise.resolve();

    const calls = invokeMock.mock.calls.map((c) => c[0]);
    expect(calls).not.toContain("create_workspace");
    expect(calls).not.toContain("create_session");
  });
});

describe("open-workspace", () => {
  it("workspace-creation from an external link is confirmed", async () => {
    dispatchDeepLink("nergal://open-workspace?path=/tmp/other");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    expect(pending.opts.body).toContain("/tmp/other");
    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
    resolveConfirm(true);
    await waitForInvoke("create_workspace");

    expect(invokeMock.mock.calls.find((c) => c[0] === "create_workspace")?.[1]).toMatchObject({
      repoPath: "/tmp/other",
    });
  });

  it("gates an unknown path and creates no workspace on decline", async () => {
    dispatchDeepLink("nergal://open-workspace?path=/tmp/other");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    resolveConfirm(false);
    await Promise.resolve();
    await Promise.resolve();

    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
  });

  it("does not gate focusing an already-known workspace", async () => {
    const ws = { ...makeWorkspace("/tmp/known"), sessions: [makeSession("ws1")] };
    appStore.set(workspacesAtom, [ws]);

    dispatchDeepLink("nergal://open-workspace?path=/tmp/known");
    await Promise.resolve();
    await Promise.resolve();

    expect(getActiveConfirm()).toBeNull();
    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
  });
});

describe("hostile input handling", () => {
  it("a malformed URL is rejected without throwing or invoking anything", () => {
    expect(() => dispatchDeepLink("not-a-url-at-all")).not.toThrow();
    expect(getActiveConfirm()).toBeNull();
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it("a well-formed URL on the wrong scheme is rejected without invoking anything", () => {
    expect(() => dispatchDeepLink("https://evil.example.com/session/new?cwd=/tmp/x")).not.toThrow();
    expect(getActiveConfirm()).toBeNull();
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it("an oversized path does not throw and still routes through the normal confirm gate", async () => {
    const hugePath = `/tmp/${"a".repeat(200_000)}`;
    expect(() => dispatchDeepLink(`nergal://open-file?path=${encodeURIComponent(hugePath)}`)).not.toThrow();
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    resolveConfirm(false);
    await Promise.resolve();
    await Promise.resolve();
    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
  });

  it("a traversal-looking payload is still gated behind an explicit confirm, not auto-executed", async () => {
    dispatchDeepLink("nergal://open-workspace?path=../../../../etc");
    const pending = await waitForPendingConfirm();
    expect(pending.opts.enterConfirms).toBe(false);
    resolveConfirm(false);
    await Promise.resolve();
    await Promise.resolve();
    expect(invokeMock.mock.calls.map((c) => c[0])).not.toContain("create_workspace");
  });

  it("an unknown action surfaces an info toast instead of throwing", () => {
    expect(() => dispatchDeepLink("nergal://not-a-real-action?x=1")).not.toThrow();
    expect(getActiveConfirm()).toBeNull();
    expect(invokeMock).not.toHaveBeenCalled();
  });
});

describe("pending confirm queue", () => {
  it("a second deep link does not bypass a pending confirm: it is queued, not coalesced", async () => {
    dispatchDeepLink("nergal://session/new?cwd=/tmp/one&prompt=first-link");
    const firstPending = await waitForPendingConfirm();
    expect(firstPending.opts.body).toContain("first-link");

    dispatchDeepLink("nergal://session/new?cwd=/tmp/two&prompt=second-link");
    await Promise.resolve();
    await Promise.resolve();
    // Still showing the first confirm — the second must not replace it.
    expect(getActiveConfirm()).toBe(firstPending);

    resolveConfirm(false);
    const secondPending = await waitForPendingConfirm();
    expect(secondPending).not.toBe(firstPending);
    expect(secondPending.opts.body).toContain("second-link");
    resolveConfirm(false);
  });
});
