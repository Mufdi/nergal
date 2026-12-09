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
  crossSessionActiveThreadMapAtom,
  crossSessionMessagesAtom,
  crossSessionThreadsAtom,
  loadCrossSessionThreads,
  setupCrossSessionListeners,
} from "@/stores/crossSession";
import { activeSessionIdAtom } from "@/stores/workspace";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("crossmsg:threads-deleted review fixes", () => {
  it("resets the messages of the open thread and does not refetch it", async () => {
    invokeImpl.current = () => Promise.resolve([]);
    const store = createStore();
    store.set(activeSessionIdAtom, "s-a");
    store.set(crossSessionActiveThreadMapAtom, { "s-a": "t1" });
    store.set(crossSessionMessagesAtom, {
      threadId: "t1",
      messages: [{ id: "m1" }],
    } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    invokeCalls.length = 0;

    handlers["crossmsg:threads-deleted"]({ thread_ids: ["t1"] });
    await flush();

    const state = store.get(crossSessionMessagesAtom);
    expect(state.threadId === null || state.messages.length === 0).toBe(true);
    expect(
      invokeCalls.filter((c) => c.cmd === "cross_session_thread_messages" && c.args?.threadId === "t1"),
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

  it("an empty thread_ids list leaves the open-thread map untouched", async () => {
    invokeImpl.current = () => Promise.resolve([]);
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    const map = { "s-a": "t1", "s-b": "t2" };
    store.set(crossSessionActiveThreadMapAtom, map);

    handlers["crossmsg:threads-deleted"]({ thread_ids: [] });
    await flush();

    expect(store.get(crossSessionActiveThreadMapAtom)).toEqual(map);
    unlisten.forEach((fn) => fn());
  });
});
