import { describe, it, expect, vi, beforeEach } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (event: { payload: unknown }) => void>);
const invokeMock = vi.hoisted(() => vi.fn(() => Promise.resolve(undefined)));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((name: string, cb: (event: { payload: unknown }) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));

import { appStore } from "@/stores/jotaiStore";
import {
  activeAgentMetadataAtom,
  availableAgentsAtom,
  codexHookNoticeVisibleAtom,
  codexHookStatusAtom,
  refreshAgents,
  setupAgentListeners,
  type AgentMetadata,
  type HookStatus,
} from "@/stores/agent";

function meta(id: string): AgentMetadata {
  return { id, display_name: id, capabilities: [] };
}

describe("Codex hook-trust notice visibility", () => {
  it.each<[string, string, HookStatus | null, boolean]>([
    ["codex session with untrusted hooks", "codex", "needs_attention", true],
    ["codex session with trusted hooks", "codex", "ok", false],
    ["codex session with an unknown status", "codex", "unknown", false],
    ["codex session before any status is cached", "codex", null, false],
    ["claude-code session with needs_attention cached", "claude-code", "needs_attention", false],
  ])("%s", (_name, agentId, status, visible) => {
    const store = createStore();
    store.set(activeAgentMetadataAtom, meta(agentId));
    store.set(codexHookStatusAtom, status);

    expect(store.get(codexHookNoticeVisibleAtom)).toBe(visible);
  });

  it("shows no notice when no session is active", () => {
    const store = createStore();
    store.set(codexHookStatusAtom, "needs_attention");

    expect(store.get(codexHookNoticeVisibleAtom)).toBe(false);
  });
});

describe("hook-trust status wiring", () => {
  beforeEach(() => {
    appStore.set(codexHookStatusAtom, null);
    appStore.set(availableAgentsAtom, []);
    invokeMock.mockClear();
  });

  it("the agents:hook-trust event stores the codex status", async () => {
    await setupAgentListeners();

    handlers["agents:hook-trust"]?.({ payload: { agent: "codex", status: "needs_attention" } });

    expect(appStore.get(codexHookStatusAtom)).toBe("needs_attention");
  });

  it("an agents:hook-trust event for another agent leaves the codex status alone", async () => {
    await setupAgentListeners();
    appStore.set(codexHookStatusAtom, "ok");

    handlers["agents:hook-trust"]?.({ payload: { agent: "claude-code", status: "needs_attention" } });

    expect(appStore.get(codexHookStatusAtom)).toBe("ok");
  });

  it("a rescan result carrying the codex hook_status refreshes the stored status", async () => {
    await setupAgentListeners();

    handlers["agents:detected"]?.({
      payload: [
        { id: "codex", installed: true, binary_path: null, config_path: null, version: null, hook_status: "needs_attention" },
      ],
    });

    expect(appStore.get(codexHookStatusAtom)).toBe("needs_attention");
  });

  it("Rescan invokes the refresh_agents command", async () => {
    await refreshAgents();

    expect(invokeMock).toHaveBeenCalledWith("refresh_agents");
  });
});
