import { describe, it, expect, vi } from "vitest";
import { createStore, Provider } from "jotai";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import { appStore } from "@/stores/jotaiStore";
import { codexThreadNoticeAtom, codexThreadStateAtom } from "@/stores/agent";
import { applyCodexThreadEvent, clearCodexThreadOnStatus, setupHookListeners } from "@/stores/hooks";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import { CodexThreadNotice } from "@/components/session/CodexThreadNotice";

const OTHER_THREAD_COPY =
  "Codex switched to another conversation. Go back to the original one; this notice clears on your next turn there.";
const FOREIGN_CWD = "/data/codex-worktrees/ab12/repo";

function storeWithActiveSession(agentId: string, sessionId = "thread-s1") {
  const store = createStore();
  store.set(workspacesAtom, [
    { id: "ws-thread", sessions: [{ id: sessionId, agent_id: agentId }] },
  ] as never);
  store.set(activeSessionIdAtom, sessionId);
  return store;
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&");
}

function render(store: ReturnType<typeof createStore>): string {
  return renderToStaticMarkup(createElement(Provider, { store }, createElement(CodexThreadNotice)));
}

describe("applyCodexThreadEvent", () => {
  it("stores the state and cwd of a session", () => {
    const next = applyCodexThreadEvent({}, { session_id: "ct-set", state: "outside_worktree", cwd: FOREIGN_CWD });

    expect(next["ct-set"]).toEqual({ state: "outside_worktree", cwd: FOREIGN_CWD });
  });

  it("replaces the previous state of the same session only", () => {
    const prev = {
      "ct-a": { state: "other_thread" as const, cwd: null },
      "ct-b": { state: "other_thread" as const, cwd: null },
    };

    const next = applyCodexThreadEvent(prev, { session_id: "ct-a", state: "ok", cwd: null });

    expect(next["ct-a"]?.state).toBe("ok");
    expect(next["ct-b"]).toEqual(prev["ct-b"]);
  });
});

describe("clearCodexThreadOnStatus", () => {
  const prev = {
    "ct-clear": { state: "other_thread" as const, cwd: null },
    "ct-keep": { state: "other_thread" as const, cwd: null },
  };

  it("drops the entry of a session whose program status is cleared", () => {
    const next = clearCodexThreadOnStatus(prev, {
      session_id: "ct-clear",
      state: null,
      kind: null,
      msg: null,
    });

    expect(next["ct-clear"]).toBeUndefined();
    expect(next["ct-keep"]).toEqual(prev["ct-keep"]);
  });

  it("keeps the entry for a status that has a state", () => {
    const next = clearCodexThreadOnStatus(prev, {
      session_id: "ct-clear",
      state: "working",
      kind: null,
      msg: null,
    });

    expect(next).toBe(prev);
  });
});

describe("session:codex-thread and session:program-status listeners", () => {
  it("the event fills the map and a null program status clears it", async () => {
    const store = appStore;
    await setupHookListeners(appStore);

    handlers["session:codex-thread"]?.({ session_id: "ct-live", state: "other_thread", cwd: null });
    expect(store.get(codexThreadStateAtom)["ct-live"]?.state).toBe("other_thread");

    handlers["session:program-status"]?.({ session_id: "ct-live", state: null, kind: null, msg: null });
    expect(store.get(codexThreadStateAtom)["ct-live"]).toBeUndefined();
  });
});

describe("codexThreadNoticeAtom", () => {
  it.each([
    ["other_thread", true],
    ["outside_worktree", true],
    ["ok", false],
  ] as const)("a codex session in %s -> visible %s", (state, visible) => {
    const store = storeWithActiveSession("codex");
    store.set(codexThreadStateAtom, { "thread-s1": { state, cwd: FOREIGN_CWD } });

    expect(store.get(codexThreadNoticeAtom) !== null).toBe(visible);
  });

  it("ignores the state of another session", () => {
    const store = storeWithActiveSession("codex");
    store.set(codexThreadStateAtom, { "someone-else": { state: "other_thread", cwd: null } });

    expect(store.get(codexThreadNoticeAtom)).toBeNull();
  });

  it("ignores a claude-code session", () => {
    const store = storeWithActiveSession("claude-code");
    store.set(codexThreadStateAtom, { "thread-s1": { state: "other_thread", cwd: null } });

    expect(store.get(codexThreadNoticeAtom)).toBeNull();
  });
});

describe("CodexThreadNotice", () => {
  it("renders the other_thread copy as an alert in the yellow notice style", () => {
    const store = storeWithActiveSession("codex");
    store.set(codexThreadStateAtom, { "thread-s1": { state: "other_thread", cwd: null } });

    const html = render(store);

    expect(html).toContain('role="alert"');
    expect(html).toContain("border-yellow-500/30 bg-yellow-500/10 text-yellow-400");
    expect(html).toContain(OTHER_THREAD_COPY);
  });

  it("renders the outside_worktree copy naming the cwd", () => {
    const store = storeWithActiveSession("codex");
    store.set(codexThreadStateAtom, { "thread-s1": { state: "outside_worktree", cwd: FOREIGN_CWD } });

    const html = render(store);

    expect(html).toMatch(
      new RegExp(
        `Codex is working in <code[^>]*>${escapeRegExp(FOREIGN_CWD)}</code>, outside this session(&#x27;|')s worktree\\.`,
      ),
    );
    expect(html).toContain("The git panel does not show those changes.");
  });

  it.each([
    ["other_thread", null],
    ["outside_worktree", FOREIGN_CWD],
  ] as const)("the text span of %s can shrink and breaks long words", (state, cwd) => {
    const store = storeWithActiveSession("codex");
    store.set(codexThreadStateAtom, { "thread-s1": { state, cwd } });

    expect(render(store)).toContain("min-w-0 break-words");
  });

  it.each([
    ["ok", "codex", "thread-s1"],
    ["other_thread", "claude-code", "thread-s1"],
    ["other_thread", "codex", "another-session"],
  ] as const)("renders nothing for state %s, agent %s, state keyed to %s", (state, agent, keyedTo) => {
    const store = storeWithActiveSession(agent);
    store.set(codexThreadStateAtom, { [keyedTo]: { state, cwd: null } });

    expect(render(store)).toBe("");
  });
});
