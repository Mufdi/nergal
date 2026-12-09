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
  crossSessionActiveConversationMapAtom,
  crossSessionMessagesAtom,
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

function messagesOf(store: ReturnType<typeof createStore>): ConversationMessages {
  return store.get(crossSessionMessagesAtom) as unknown as ConversationMessages;
}

function keyOf(args?: Record<string, unknown>) {
  return (args?.participants as string[]).join("|");
}

function serveMessagesByConversation(...listedKeys: string[]) {
  invokeImpl.current = (cmd, args) => {
    if (cmd === "cross_session_conversation_messages") {
      return Promise.resolve([{ thread: { id: "t" }, messages: [{ id: `msg-of-${keyOf(args)}` }] }]);
    }
    return Promise.resolve(cmd === "cross_session_conversations" ? conversationsFor(...listedKeys) : []);
  };
}

const view = (key: string) => ({
  key,
  threads: [{ thread: { id: "t" }, messages: [{ id: `msg-of-${key}` }] }],
});

describe("conversation messages follow the active session", () => {
  it("activating a session with an open conversation loads that conversation's messages", async () => {
    serveMessagesByConversation("ws-a|ws-x", "ws-b|ws-y");
    const store = createStore();
    store.set(activeSessionIdAtom, "ws-a");
    store.set(crossSessionActiveConversationMapAtom, { "ws-a": "ws-a|ws-x", "ws-b": "ws-b|ws-y" });
    store.set(crossSessionMessagesAtom, { key: "ws-a|ws-x", threads: [{ thread: { id: "t" }, messages: [{ id: "old" }] }] } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    store.set(activeSessionIdAtom, "ws-b");
    await flush();

    expect(messagesOf(store)).toEqual(view("ws-b|ws-y"));
    unlisten.forEach((fn) => fn());
  });

  it("switching away and back restores the first session's conversation messages", async () => {
    serveMessagesByConversation("rt-a|rt-x", "rt-b|rt-y");
    const store = createStore();
    store.set(activeSessionIdAtom, "rt-a");
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    store.set(crossSessionActiveConversationMapAtom, { "rt-a": "rt-a|rt-x", "rt-b": "rt-b|rt-y" });

    store.set(activeSessionIdAtom, "rt-b");
    await flush();
    store.set(activeSessionIdAtom, "rt-a");
    await flush();

    expect(messagesOf(store)).toEqual(view("rt-a|rt-x"));
    unlisten.forEach((fn) => fn());
  });

  it("a background participant's conversation loads once its session becomes active", async () => {
    serveMessagesByConversation("bg-b|bg-c");
    const store = createStore();
    store.set(activeSessionIdAtom, "bg-a");
    store.set(configAtom, { cross_session: { enabled: true } } as never);
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    handlers["crossmsg:new"]({ thread_id: "bg-t2", from: "bg-b", to: "bg-c", participants: ["bg-b", "bg-c"] });
    await flush();
    store.set(activeSessionIdAtom, "bg-c");
    await flush();

    expect(messagesOf(store)).toEqual(view("bg-b|bg-c"));
    unlisten.forEach((fn) => fn());
  });

  it("a late result for the previous selection is dropped after another switch", async () => {
    const pending: Record<string, (value: unknown) => void> = {};
    invokeImpl.current = (cmd, args) =>
      cmd === "cross_session_conversation_messages"
        ? new Promise((resolve) => {
            pending[keyOf(args)] = resolve;
          })
        : Promise.resolve(cmd === "cross_session_conversations" ? conversationsFor("lt-b|lt-y", "lt-c|lt-z") : []);
    const store = createStore();
    store.set(activeSessionIdAtom, "lt-a");
    store.set(crossSessionActiveConversationMapAtom, { "lt-b": "lt-b|lt-y", "lt-c": "lt-c|lt-z" });
    const unlisten = await setupCrossSessionListeners(store);
    await flush();

    store.set(activeSessionIdAtom, "lt-b");
    await flush();
    expect(pending["lt-b|lt-y"]).toBeDefined();
    store.set(activeSessionIdAtom, "lt-c");
    await flush();
    expect(pending["lt-c|lt-z"]).toBeDefined();

    pending["lt-c|lt-z"]([{ thread: { id: "t3" }, messages: [{ id: "lt-m3" }] }]);
    await flush();
    pending["lt-b|lt-y"]([{ thread: { id: "t2" }, messages: [{ id: "lt-m2" }] }]);
    await flush();

    expect(messagesOf(store)).toEqual({ key: "lt-c|lt-z", threads: [{ thread: { id: "t3" }, messages: [{ id: "lt-m3" }] }] });
    unlisten.forEach((fn) => fn());
  });
});
