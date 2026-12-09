import { describe, it, expect, vi } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const invokeImpl = vi.hoisted(() => ({
  current: (() => Promise.resolve([])) as (cmd: string, args?: Record<string, unknown>) => Promise<unknown>,
}));
const invokeCalls = vi.hoisted(() => [] as { cmd: string; args?: Record<string, unknown> }[]);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn((cmd: string, args?: Record<string, unknown>) => {
    invokeCalls.push({ cmd, args });
    return invokeImpl.current(cmd, args);
  }),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import {
  crossSessionActiveConversationAtom,
  crossSessionActiveConversationMapAtom,
  crossSessionActiveParticipantsAtom,
  crossSessionConversationsAtom,
  crossSessionMessagesAtom,
  crossSessionThreadsAtom,
  fetchConversationMessages,
  loadCrossSessionConversations,
  loadLiveSessions,
  setupCrossSessionListeners,
  type CrossSessionConversation,
  type CrossSessionThread,
} from "@/stores/crossSession";
import { configAtom } from "@/stores/config";
import { liveSessionIdsAtom } from "@/stores/sessionColors";
import { activeSessionIdAtom } from "@/stores/workspace";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function conv(key: string, over: Partial<CrossSessionConversation> = {}): CrossSessionConversation {
  return {
    key,
    participants: key.split("|"),
    thread_ids: [`t-${key}`],
    status: "active",
    last_message_at: 1,
    last_message_preview: "hi",
    last_from: key.split("|")[0],
    summary: null,
    unread: false,
    unread_by: {},
    ...over,
  };
}

function callsOf(cmd: string) {
  return invokeCalls.filter((c) => c.cmd === cmd);
}

describe("loadCrossSessionConversations", () => {
  it("invokes cross_session_conversations and stores the result", async () => {
    invokeCalls.length = 0;
    invokeImpl.current = (cmd) => Promise.resolve(cmd === "cross_session_conversations" ? [conv("A|B")] : []);
    const store = createStore();

    await loadCrossSessionConversations(store);

    expect(callsOf("cross_session_conversations")).toHaveLength(1);
    expect(store.get(crossSessionConversationsAtom).map((c) => c.key)).toEqual(["A|B"]);
  });

  it("keeps the newest list when an older request resolves last", async () => {
    const resolvers: ((value: unknown) => void)[] = [];
    invokeImpl.current = () => new Promise((resolve) => resolvers.push(resolve));
    const store = createStore();

    const first = loadCrossSessionConversations(store);
    const second = loadCrossSessionConversations(store);
    resolvers[1]([conv("N|W")]);
    await second;
    resolvers[0]([conv("O|L")]);
    await first;

    expect(store.get(crossSessionConversationsAtom).map((c) => c.key)).toEqual(["N|W"]);
  });

  it("a list load without the open key returns the session to the list", async () => {
    invokeImpl.current = (cmd) => Promise.resolve(cmd === "cross_session_conversations" ? [conv("C|D")] : []);
    const store = createStore();
    store.set(activeSessionIdAtom, "A");
    store.set(crossSessionActiveConversationMapAtom, { A: "A|B", C: "C|D" });

    await loadCrossSessionConversations(store);

    expect(store.get(crossSessionActiveConversationAtom)).toBeNull();
    expect(store.get(crossSessionActiveConversationMapAtom)).toEqual({ C: "C|D" });
  });

  it("a list load that still contains the open key keeps it", async () => {
    invokeImpl.current = (cmd) => Promise.resolve(cmd === "cross_session_conversations" ? [conv("A|B")] : []);
    const store = createStore();
    store.set(activeSessionIdAtom, "A");
    store.set(crossSessionActiveConversationMapAtom, { A: "A|B" });

    await loadCrossSessionConversations(store);

    expect(store.get(crossSessionActiveConversationAtom)).toBe("A|B");
  });
});

describe("loadLiveSessions", () => {
  it("invokes cross_session_live_sessions and stores the ids", async () => {
    invokeCalls.length = 0;
    invokeImpl.current = (cmd) => Promise.resolve(cmd === "cross_session_live_sessions" ? ["A", "C"] : []);
    const store = createStore();

    await loadLiveSessions(store);

    expect(callsOf("cross_session_live_sessions")).toHaveLength(1);
    expect(store.get(liveSessionIdsAtom)).toEqual(new Set(["A", "C"]));
  });
});

describe("fetchConversationMessages", () => {
  const result = (id: string) => [{ thread: { id: `t-${id}` }, messages: [{ id }] }];

  it("invokes cross_session_conversation_messages with the participants of the key", async () => {
    invokeCalls.length = 0;
    invokeImpl.current = () => Promise.resolve(result("m1"));
    const store = createStore();
    store.set(activeSessionIdAtom, "A");
    store.set(crossSessionActiveConversationAtom, "A|B|C");

    await fetchConversationMessages(store, "A|B|C");

    expect(callsOf("cross_session_conversation_messages")[0].args).toEqual({
      participants: ["A", "B", "C"],
    });
    const state = store.get(crossSessionMessagesAtom);
    expect(state.key).toBe("A|B|C");
    expect(state.threads).toEqual(result("m1"));
  });

  it("drops a result for a conversation no longer open in the active session", async () => {
    let resolveFetch: (value: unknown) => void = () => {};
    invokeImpl.current = () =>
      new Promise((resolve) => {
        resolveFetch = resolve;
      });
    const store = createStore();
    store.set(activeSessionIdAtom, "C");
    store.set(crossSessionActiveConversationAtom, "C|D");
    const pending = fetchConversationMessages(store, "C|D");

    store.set(activeSessionIdAtom, "A");
    store.set(crossSessionActiveConversationAtom, "A|B");
    store.set(crossSessionMessagesAtom, { key: "A|B", threads: [{ thread: { id: "tAB" }, messages: [] }] } as never);
    resolveFetch(result("late"));
    await pending;

    expect(store.get(crossSessionMessagesAtom).key).toBe("A|B");
  });

  it("drops a fetch superseded by a newer fetch of the same conversation", async () => {
    const resolvers: ((value: unknown) => void)[] = [];
    invokeImpl.current = () => new Promise((resolve) => resolvers.push(resolve));
    const store = createStore();
    store.set(activeSessionIdAtom, "A");
    store.set(crossSessionActiveConversationAtom, "A|B");

    const first = fetchConversationMessages(store, "A|B");
    const second = fetchConversationMessages(store, "A|B");
    resolvers[1](result("new"));
    await second;
    resolvers[0](result("old"));
    await first;

    expect(store.get(crossSessionMessagesAtom).threads).toEqual(result("new"));
  });
});

describe("crossmsg:new", () => {
  it("a 3-participant payload writes the exact sorted key for each participant", async () => {
    invokeImpl.current = (cmd) =>
      Promise.resolve(cmd === "cross_session_conversations" ? [conv("a|b|c")] : []);
    const store = createStore();
    store.set(activeSessionIdAtom, "z");
    store.set(configAtom, { cross_session: { enabled: true } } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    handlers["crossmsg:new"]({ thread_id: "t9", from: "c", to: "a", participants: ["c", "a", "b"] });
    await flush();

    const map = store.get(crossSessionActiveConversationMapAtom);
    expect(map.a).toBe("a|b|c");
    expect(map.b).toBe("a|b|c");
    expect(map.c).toBe("a|b|c");
    expect(map.z).toBeUndefined();
    unlisten.forEach((fn) => fn());
  });
});

describe("session:liveness", () => {
  it("refetches the live sessions", async () => {
    invokeImpl.current = (cmd) => Promise.resolve(cmd === "cross_session_live_sessions" ? ["X"] : []);
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    invokeCalls.length = 0;

    expect(handlers["session:liveness"]).toBeTypeOf("function");
    handlers["session:liveness"](undefined);
    await flush();

    expect(callsOf("cross_session_live_sessions")).toHaveLength(1);
    expect(store.get(liveSessionIdsAtom)).toEqual(new Set(["X"]));
    unlisten.forEach((fn) => fn());
  });
});

describe("crossSessionActiveParticipantsAtom", () => {
  it("still derives from the active threads", () => {
    const store = createStore();
    store.set(crossSessionThreadsAtom, [
      { id: "t1", status: "active", participants: ["A", "B"] },
      { id: "t2", status: "closed", participants: ["C", "D"] },
    ] as unknown as CrossSessionThread[]);

    expect(store.get(crossSessionActiveParticipantsAtom)).toEqual(new Set(["A", "B"]));
  });
});
