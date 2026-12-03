import { describe, it, expect, vi } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const invokeImpl = vi.hoisted(() => ({
  current: (() => Promise.resolve([])) as (cmd: string, args?: Record<string, unknown>) => Promise<unknown>,
}));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn((cmd: string, args?: Record<string, unknown>) => invokeImpl.current(cmd, args)),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import {
  crossSessionActiveThreadMapAtom,
  crossSessionMessagesAtom,
  setupCrossSessionListeners,
} from "@/stores/crossSession";
import { configAtom } from "@/stores/config";
import { activeSessionIdAtom } from "@/stores/workspace";

interface ThreadMessages {
  threadId: string | null;
  messages: { id: string }[];
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function messagesOf(store: ReturnType<typeof createStore>): ThreadMessages {
  return store.get(crossSessionMessagesAtom) as unknown as ThreadMessages;
}

function serveMessagesByThread() {
  invokeImpl.current = (cmd, args) =>
    cmd === "cross_session_thread_messages"
      ? Promise.resolve([{ id: `msg-of-${String(args?.threadId)}` }])
      : Promise.resolve([]);
}

describe("thread messages follow the active session", () => {
  it("activating a session with an open thread loads that thread's messages", async () => {
    serveMessagesByThread();
    const store = createStore();
    store.set(activeSessionIdAtom, "ws-a");
    store.set(crossSessionActiveThreadMapAtom, { "ws-a": "ws-t1", "ws-b": "ws-t2" });
    store.set(crossSessionMessagesAtom, { threadId: "ws-t1", messages: [{ id: "old" }] } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    store.set(activeSessionIdAtom, "ws-b");
    await flush();

    expect(messagesOf(store)).toEqual({ threadId: "ws-t2", messages: [{ id: "msg-of-ws-t2" }] });
    unlisten.forEach((fn) => fn());
  });

  it("switching away and back restores the first session's thread messages", async () => {
    serveMessagesByThread();
    const store = createStore();
    store.set(activeSessionIdAtom, "rt-a");
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    store.set(crossSessionActiveThreadMapAtom, { "rt-a": "rt-t1", "rt-b": "rt-t2" });

    store.set(activeSessionIdAtom, "rt-b");
    await flush();
    store.set(activeSessionIdAtom, "rt-a");
    await flush();

    expect(messagesOf(store)).toEqual({ threadId: "rt-t1", messages: [{ id: "msg-of-rt-t1" }] });
    unlisten.forEach((fn) => fn());
  });

  it("a background participant's thread loads once its session becomes active", async () => {
    serveMessagesByThread();
    const store = createStore();
    store.set(activeSessionIdAtom, "bg-a");
    store.set(configAtom, { cross_session: { enabled: true } } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    handlers["crossmsg:new"]({ thread_id: "bg-t2", from: "bg-b", to: "bg-c" });
    await flush();
    store.set(activeSessionIdAtom, "bg-c");
    await flush();

    expect(messagesOf(store)).toEqual({ threadId: "bg-t2", messages: [{ id: "msg-of-bg-t2" }] });
    unlisten.forEach((fn) => fn());
  });

  it("a late result for the previous selection is dropped after another switch", async () => {
    const pending: Record<string, (value: unknown) => void> = {};
    invokeImpl.current = (cmd, args) =>
      cmd === "cross_session_thread_messages"
        ? new Promise((resolve) => {
            pending[String(args?.threadId)] = resolve;
          })
        : Promise.resolve([]);
    const store = createStore();
    store.set(activeSessionIdAtom, "lt-a");
    store.set(crossSessionActiveThreadMapAtom, { "lt-b": "lt-t2", "lt-c": "lt-t3" });
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    store.set(activeSessionIdAtom, "lt-b");
    await flush();
    expect(pending["lt-t2"]).toBeDefined();
    store.set(activeSessionIdAtom, "lt-c");
    await flush();
    expect(pending["lt-t3"]).toBeDefined();

    pending["lt-t3"]([{ id: "lt-m3" }]);
    await flush();
    pending["lt-t2"]([{ id: "lt-m2" }]);
    await flush();

    expect(messagesOf(store)).toEqual({ threadId: "lt-t3", messages: [{ id: "lt-m3" }] });
    unlisten.forEach((fn) => fn());
  });
});
