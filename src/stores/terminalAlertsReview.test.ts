import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const invokeMock = vi.hoisted(() => vi.fn(async (_cmd: string, _args?: unknown) => undefined));

vi.mock("@/lib/tauri", () => ({
  invoke: (...a: [string, unknown?]) => invokeMock(...a),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ isFocused: () => Promise.resolve(false) }),
}));
vi.mock("@/components/terminal/terminalService", () => ({
  destroy: vi.fn(),
  hasTerminal: vi.fn(() => false),
}));

import type { TerminalProgressPayload } from "@/lib/types";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import { setupHookListeners } from "@/stores/hooks";
import { pruneSessionStateAction, reopenSessionState } from "@/stores/sessionScope";
import {
  handleTerminalProgress,
  rowProgressAtomFor,
  termProgressAtomFor,
} from "@/stores/terminalProgress";
import { auxTermKey, freeShellKey } from "@/lib/shellPane";
import { paneTerminalKey } from "@/components/terminal/TerminalProgressBar";
import { workspacesAtom } from "@/stores/workspace";

const flush = () => new Promise((resolve) => setTimeout(resolve, 20));

function progress(over: Partial<TerminalProgressPayload>): TerminalProgressPayload {
  return { term_key: "S1", session_id: "S1", pty_id: "P1", state: "normal", value: 40, ...over };
}

describe("per-terminal progress routing", () => {
  it("auxiliary shell progress never shows on the owner's pane header key", () => {
    const store = createStore();
    handleTerminalProgress(store, progress({ term_key: "S1::x1", state: "error", value: 10 }));
    expect(store.get(termProgressAtomFor(paneTerminalKey({ sessionId: "S1" } as never)))).toBeNull();
    expect(store.get(termProgressAtomFor(auxTermKey("S1", "x1")))?.state).toBe("error");
    expect(store.get(rowProgressAtomFor("S1"))?.state).toBe("error");
  });

  it("the agent terminal bar shows on the pane header and is not shadowed by an aux shell", () => {
    const store = createStore();
    handleTerminalProgress(store, progress({ term_key: "S2::x1", session_id: "S2", value: 90 }));
    handleTerminalProgress(store, progress({ term_key: "S2", session_id: "S2", value: 20 }));
    expect(store.get(termProgressAtomFor("S2"))?.value).toBe(20);
    expect(store.get(termProgressAtomFor("S2::x1"))?.value).toBe(90);
  });

  it("a free shell shows on its own pane but has no row", () => {
    const store = createStore();
    const key = freeShellKey("f1");
    handleTerminalProgress(store, progress({ term_key: key, session_id: null, value: 55 }));
    expect(store.get(termProgressAtomFor(key))?.value).toBe(55);
    expect(store.get(rowProgressAtomFor("free"))).toBeNull();
  });

  it("pruning a session releases its derived atoms and keeps other sessions'", () => {
    const store = createStore();
    const row = rowProgressAtomFor("P1s");
    const term = termProgressAtomFor("P1s");
    const auxTerm = termProgressAtomFor("P1s::x1");
    const other = termProgressAtomFor("P10");
    store.set(pruneSessionStateAction, "P1s");
    expect(rowProgressAtomFor("P1s")).not.toBe(row);
    expect(termProgressAtomFor("P1s")).not.toBe(term);
    expect(termProgressAtomFor("P1s::x1")).not.toBe(auxTerm);
    expect(termProgressAtomFor("P10")).toBe(other);
    reopenSessionState("P1s");
  });
});

describe("terminal:alert after the owner session closed", () => {
  beforeEach(() => {
    invokeMock.mockClear();
    appStore.set(configAtom, { ...appStore.get(configAtom), notification_level: "all" });
  });

  it("drops a toast whose owner session is closed and notifies again once it resumes", async () => {
    const store = createStore();
    store.set(workspacesAtom, []);
    const unlisteners: UnlistenFn[] = await setupHookListeners(store);
    const toast = {
      term_key: "S9::x1",
      session_id: "S9",
      pty_id: "P1",
      kind: "notify",
      title: null,
      body: "late",
    };
    appStore.set(pruneSessionStateAction, "S9");
    handlers["terminal:alert"](toast);
    await flush();
    expect(invokeMock.mock.calls.filter((c) => c[0] === "send_notification")).toEqual([]);
    reopenSessionState("S9");
    handlers["terminal:alert"](toast);
    await flush();
    expect(invokeMock.mock.calls.filter((c) => c[0] === "send_notification")).toHaveLength(1);
    unlisteners.forEach((u) => u());
  });
});
