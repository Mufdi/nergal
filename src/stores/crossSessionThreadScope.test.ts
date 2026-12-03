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
  crossSessionActiveThreadAtom,
  crossSessionActiveThreadMapAtom,
  crossSessionMessagesAtom,
  selectCrossSessionThreadLive,
  setupCrossSessionListeners,
} from "@/stores/crossSession";
import { configAtom } from "@/stores/config";
import { activeSessionIdAtom } from "@/stores/workspace";

interface ThreadMessages {
  threadId: string | null;
  messages: { id: string }[];
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function freshStore(activeSession: string) {
  invokeImpl.current = () => Promise.resolve([]);
  const store = createStore();
  store.set(activeSessionIdAtom, activeSession);
  return store;
}

function messagesOf(store: ReturnType<typeof createStore>): ThreadMessages {
  return store.get(crossSessionMessagesAtom) as unknown as ThreadMessages;
}

describe("per-session open thread", () => {
  it("switching tabs restores each session's thread", () => {
    const store = freshStore("sw-b");
    store.set(crossSessionActiveThreadAtom, "sw-t2");
    store.set(activeSessionIdAtom, "sw-a");
    store.set(crossSessionActiveThreadAtom, "sw-t1");

    store.set(activeSessionIdAtom, "sw-b");
    expect(store.get(crossSessionActiveThreadAtom)).toBe("sw-t2");

    store.set(activeSessionIdAtom, "sw-a");
    expect(store.get(crossSessionActiveThreadAtom)).toBe("sw-t1");
  });

  it("a session without an open thread shows the list", () => {
    const store = freshStore("ls-a");
    store.set(crossSessionActiveThreadAtom, "ls-t1");

    store.set(activeSessionIdAtom, "ls-c");

    expect(store.get(crossSessionActiveThreadAtom)).toBeNull();
  });

  it("traffic between other sessions does not change the open thread", async () => {
    const store = freshStore("tr-a");
    store.set(configAtom, { cross_session: { enabled: true } } as never);
    store.set(crossSessionActiveThreadAtom, "tr-t1");
    const unlisten = await setupCrossSessionListeners(store);

    handlers["crossmsg:new"]({ thread_id: "tr-t2", from: "tr-b", to: "tr-c" });
    await flush();

    expect(store.get(crossSessionActiveThreadAtom)).toBe("tr-t1");
    const map = store.get(crossSessionActiveThreadMapAtom);
    expect(map["tr-a"]).toBe("tr-t1");
    expect(map["tr-b"]).toBe("tr-t2");
    expect(map["tr-c"]).toBe("tr-t2");
    unlisten.forEach((fn) => fn());
  });

  it("a late fetch for another thread is dropped", async () => {
    const store = freshStore("lf-b");
    let resolveFetch: (value: unknown) => void = () => {};
    invokeImpl.current = (cmd) =>
      cmd === "cross_session_thread_messages"
        ? new Promise((resolve) => {
            resolveFetch = resolve;
          })
        : Promise.resolve([]);

    const pending = selectCrossSessionThreadLive(store, "lf-t2");
    store.set(activeSessionIdAtom, "lf-a");
    store.set(crossSessionActiveThreadAtom, "lf-t1");
    store.set(crossSessionMessagesAtom, { threadId: "lf-t1", messages: [{ id: "lf-m1" }] } as never);

    resolveFetch([{ id: "lf-m2" }]);
    await pending;

    expect(messagesOf(store)).toEqual({ threadId: "lf-t1", messages: [{ id: "lf-m1" }] });
  });
});
