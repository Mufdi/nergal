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
  crossSessionActiveConversationMapAtom,
  crossSessionMessagesAtom,
  crossSessionThreadsAtom,
  loadCrossSessionThreads,
  setupCrossSessionListeners,
} from "@/stores/crossSession";
import { activeSessionIdAtom } from "@/stores/workspace";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

const conversation = (key: string) => ({
  key,
  participants: key.split("|"),
  thread_ids: [],
  status: "active",
  last_message_at: 1,
  last_message_preview: "",
  last_from: "",
  summary: null,
  unread: false,
  unread_by: {},
});

describe("crossmsg:threads-deleted review fixes", () => {
  it("resets the messages of the open conversation and does not refetch it", async () => {
    let listedKeys = ["s-a|s-b"];
    invokeImpl.current = (cmd) =>
      Promise.resolve(cmd === "cross_session_conversations" ? listedKeys.map(conversation) : []);
    const store = createStore();
    store.set(activeSessionIdAtom, "s-a");
    store.set(crossSessionActiveConversationMapAtom, { "s-a": "s-a|s-b" });
    store.set(crossSessionMessagesAtom, {
      key: "s-a|s-b",
      threads: [{ thread: { id: "t1" }, messages: [{ id: "m1" }] }],
    } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    invokeCalls.length = 0;
    listedKeys = [];

    handlers["crossmsg:threads-deleted"]({ thread_ids: ["t1"] });
    await flush();

    const state = store.get(crossSessionMessagesAtom);
    expect(state.key === null || state.threads.length === 0).toBe(true);
    expect(
      invokeCalls.filter(
        (c) =>
          c.cmd === "cross_session_conversation_messages" &&
          (c.args?.participants as string[] | undefined)?.join("|") === "s-a|s-b",
      ),
    ).toEqual([]);
    unlisten.forEach((fn) => fn());
  });

  it("keeps the newest thread list when an older request resolves last", async () => {
    const resolvers: ((value: unknown) => void)[] = [];
    invokeImpl.current = () => new Promise((resolve) => resolvers.push(resolve));
    const store = createStore();

    const first = loadCrossSessionThreads(store);
    const second = loadCrossSessionThreads(store);
    resolvers[1]([{ id: "new" }]);
    await second;
    resolvers[0]([{ id: "old" }]);
    await first;

    expect(store.get(crossSessionThreadsAtom)).toEqual([{ id: "new" }]);
  });

  it("an empty thread_ids list leaves the open-conversation map untouched", async () => {
    invokeImpl.current = (cmd) =>
      Promise.resolve(cmd === "cross_session_conversations" ? ["s-a|s-x", "s-b|s-y"].map(conversation) : []);
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    const map = { "s-a": "s-a|s-x", "s-b": "s-b|s-y" };
    store.set(crossSessionActiveConversationMapAtom, map);

    handlers["crossmsg:threads-deleted"]({ thread_ids: [] });
    await flush();

    expect(store.get(crossSessionActiveConversationMapAtom)).toEqual(map);
    unlisten.forEach((fn) => fn());
  });
});
