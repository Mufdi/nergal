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
  crossSessionActiveConversationAtom,
  crossSessionActiveConversationMapAtom,
  crossSessionMessagesAtom,
  fetchConversationMessages,
  setupCrossSessionListeners,
} from "@/stores/crossSession";
import { configAtom } from "@/stores/config";
import { activeSessionIdAtom } from "@/stores/workspace";

interface ConversationMessages {
  key: string | null;
  threads: { thread: { id: string }; messages: { id: string }[] }[];
}

function conversationsFor(...keys: string[]) {
  return keys.map((key) => ({
    key,
    participants: key.split("|"),
    thread_ids: [`t-${key}`],
    status: "active",
    last_message_at: 1,
    last_message_preview: "",
    last_from: key.split("|")[0],
    summary: null,
    unread: false,
    unread_by: {},
  }));
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function freshStore(activeSession: string, ...listedKeys: string[]) {
  invokeImpl.current = (cmd) =>
    Promise.resolve(cmd === "cross_session_conversations" ? conversationsFor(...listedKeys) : []);
  const store = createStore();
  store.set(activeSessionIdAtom, activeSession);
  return store;
}

function messagesOf(store: ReturnType<typeof createStore>): ConversationMessages {
  return store.get(crossSessionMessagesAtom) as unknown as ConversationMessages;
}

describe("per-session open conversation", () => {
  it("switching tabs restores each session's thread", () => {
    const store = freshStore("sw-b");
    store.set(crossSessionActiveConversationAtom, "sw-c|sw-d");
    store.set(activeSessionIdAtom, "sw-a");
    store.set(crossSessionActiveConversationAtom, "sw-a|sw-b");

    store.set(activeSessionIdAtom, "sw-b");
    expect(store.get(crossSessionActiveConversationAtom)).toBe("sw-c|sw-d");

    store.set(activeSessionIdAtom, "sw-a");
    expect(store.get(crossSessionActiveConversationAtom)).toBe("sw-a|sw-b");
  });

  it("a session without an open thread shows the list", () => {
    const store = freshStore("ls-a");
    store.set(crossSessionActiveConversationAtom, "ls-a|ls-b");

    store.set(activeSessionIdAtom, "ls-c");

    expect(store.get(crossSessionActiveConversationAtom)).toBeNull();
  });

  it("traffic between other sessions does not change the open thread", async () => {
    const store = freshStore("tr-a", "tr-a|tr-b", "tr-b|tr-c");
    store.set(configAtom, { cross_session: { enabled: true } } as never);
    store.set(crossSessionActiveConversationAtom, "tr-a|tr-b");
    const unlisten = await setupCrossSessionListeners(store);

    handlers["crossmsg:new"]({
      thread_id: "tr-t2",
      from: "tr-b",
      to: "tr-c",
      participants: ["tr-b", "tr-c"],
    });
    await flush();

    expect(store.get(crossSessionActiveConversationAtom)).toBe("tr-a|tr-b");
    const map = store.get(crossSessionActiveConversationMapAtom);
    expect(map["tr-a"]).toBe("tr-a|tr-b");
    expect(map["tr-b"]).toBe("tr-b|tr-c");
    expect(map["tr-c"]).toBe("tr-b|tr-c");
    unlisten.forEach((fn) => fn());
  });

  it("a late fetch for another thread is dropped", async () => {
    const store = freshStore("lf-b", "lf-a|lf-b", "lf-b|lf-c");
    let resolveFetch: (value: unknown) => void = () => {};
    invokeImpl.current = (cmd) =>
      cmd === "cross_session_conversation_messages"
        ? new Promise((resolve) => {
            resolveFetch = resolve;
          })
        : Promise.resolve([]);

    store.set(crossSessionActiveConversationAtom, "lf-b|lf-c");
    const pending = fetchConversationMessages(store, "lf-b|lf-c");
    store.set(activeSessionIdAtom, "lf-a");
    store.set(crossSessionActiveConversationAtom, "lf-a|lf-b");
    const own = [{ thread: { id: "lf-t1" }, messages: [{ id: "lf-m1" }] }];
    store.set(crossSessionMessagesAtom, { key: "lf-a|lf-b", threads: own } as never);

    resolveFetch([{ thread: { id: "lf-t2" }, messages: [{ id: "lf-m2" }] }]);
    await pending;

    expect(messagesOf(store)).toEqual({ key: "lf-a|lf-b", threads: own });
  });
});
