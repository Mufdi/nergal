import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (event: { payload: unknown }) => void>);
const invokeMock = vi.hoisted(() => vi.fn((_cmd: string): Promise<unknown> => Promise.resolve(undefined)));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((name: string, cb: (event: { payload: unknown }) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));

import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import {
  RESCAN_TIMEOUT_MS,
  codexHookNoticeVisibleAtom,
  codexHookStatusAtom,
  codexRescanBusyAtom,
  rescanCodexHooks,
  setupAgentListeners,
} from "@/stores/agent";

const codexEntry = (hook_status?: string) => ({
  id: "codex",
  installed: true,
  binary_path: null,
  config_path: null,
  version: null,
  ...(hook_status ? { hook_status } : {}),
});

describe("notice visibility from the active session row", () => {
  it.each([
    ["codex", "needs_attention", true],
    ["claude-code", "needs_attention", false],
    ["codex", "ok", false],
  ])("agent_id %s with status %s", (agentId, status, visible) => {
    const store = createStore();
    store.set(workspacesAtom, [{ id: "w1", sessions: [{ id: "s1", agent_id: agentId }] }] as never);
    store.set(activeSessionIdAtom, "s1");
    store.set(codexHookStatusAtom, status as never);

    expect(store.get(codexHookNoticeVisibleAtom)).toBe(visible);
  });
});

describe("hook-trust store wiring", () => {
  beforeEach(() => {
    appStore.set(codexHookStatusAtom, null);
    appStore.set(codexRescanBusyAtom, false);
    invokeMock.mockReset();
    invokeMock.mockImplementation(() => Promise.resolve(undefined));
  });

  it("a codex entry without hook_status clears a previous needs_attention", async () => {
    await setupAgentListeners();
    appStore.set(codexHookStatusAtom, "needs_attention");

    handlers["agents:detected"]?.({ payload: [codexEntry()] });

    expect(appStore.get(codexHookStatusAtom)).toBeNull();
  });

  it("a detection without any codex entry keeps the status", async () => {
    await setupAgentListeners();
    appStore.set(codexHookStatusAtom, "needs_attention");

    handlers["agents:detected"]?.({ payload: [] });

    expect(appStore.get(codexHookStatusAtom)).toBe("needs_attention");
  });

  it("drops a list_available_agents response that a hook-trust event overtook", async () => {
    let resolveList: (value: unknown) => void = () => {};
    invokeMock.mockImplementation((cmd: string) =>
      cmd === "list_available_agents"
        ? new Promise((resolve) => {
            resolveList = resolve;
          })
        : Promise.resolve(undefined),
    );
    await setupAgentListeners();

    handlers["agents:hook-trust"]?.({ payload: { agent: "codex", status: "needs_attention" } });
    resolveList([codexEntry("ok")]);
    await Promise.resolve();
    await Promise.resolve();

    expect(appStore.get(codexHookStatusAtom)).toBe("needs_attention");
  });

  it("applies a list_available_agents response when no event arrived meanwhile", async () => {
    invokeMock.mockImplementation((cmd: string) =>
      Promise.resolve(cmd === "list_available_agents" ? [codexEntry("needs_attention")] : undefined),
    );
    await setupAgentListeners();
    await Promise.resolve();
    await Promise.resolve();

    expect(appStore.get(codexHookStatusAtom)).toBe("needs_attention");
  });

  it("logs a failed list_available_agents instead of swallowing it", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    invokeMock.mockImplementation((cmd: string) =>
      cmd === "list_available_agents" ? Promise.reject(new Error("boom")) : Promise.resolve(undefined),
    );
    await setupAgentListeners();
    await Promise.resolve();
    await Promise.resolve();

    expect(warn).toHaveBeenCalled();
    warn.mockRestore();
  });
});

describe("rescan busy state", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    appStore.set(codexRescanBusyAtom, false);
    invokeMock.mockReset();
    invokeMock.mockImplementation(() => Promise.resolve(undefined));
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("stays busy after refresh_agents returns until the hook-trust event", async () => {
    await setupAgentListeners();
    await rescanCodexHooks();
    expect(appStore.get(codexRescanBusyAtom)).toBe(true);

    handlers["agents:hook-trust"]?.({ payload: { agent: "codex", status: "ok" } });

    expect(appStore.get(codexRescanBusyAtom)).toBe(false);
  });

  it("gives up after the timeout when no event arrives", async () => {
    await rescanCodexHooks();
    expect(appStore.get(codexRescanBusyAtom)).toBe(true);

    vi.advanceTimersByTime(RESCAN_TIMEOUT_MS);

    expect(appStore.get(codexRescanBusyAtom)).toBe(false);
  });

  it("clears busy and rethrows when the command fails", async () => {
    invokeMock.mockImplementation(() => Promise.reject(new Error("ipc")));

    await expect(rescanCodexHooks()).rejects.toThrow("ipc");

    expect(appStore.get(codexRescanBusyAtom)).toBe(false);
  });

  it("ignores a hook-trust event for another agent", async () => {
    await setupAgentListeners();
    await rescanCodexHooks();

    handlers["agents:hook-trust"]?.({ payload: { agent: "claude-code", status: "ok" } });

    expect(appStore.get(codexRescanBusyAtom)).toBe(true);
  });
});
