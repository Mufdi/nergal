import { describe, it, expect, vi } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const invokeCalls = vi.hoisted(() => [] as string[]);
const listed = vi.hoisted(() => ({ keys: [] as string[] }));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn((cmd: string) => {
    invokeCalls.push(cmd);
    if (cmd === "cross_session_unread_counts") return Promise.resolve({});
    if (cmd === "cross_session_conversations") {
      return Promise.resolve(
        listed.keys.map((key) => ({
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
        })),
      );
    }
    return Promise.resolve([]);
  }),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import { crossSessionActiveConversationMapAtom, setupCrossSessionListeners } from "@/stores/crossSession";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("crossmsg:threads-deleted", () => {
  it("reloads threads, conversations and unread counts and prunes only the vanished conversation from the open map", async () => {
    listed.keys = ["s-a|s-b", "s-b|s-c"];
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    store.set(crossSessionActiveConversationMapAtom, {
      "s-a": "s-a|s-b",
      "s-b": "s-b|s-c",
      "s-c": "s-a|s-b",
    });
    invokeCalls.length = 0;
    listed.keys = ["s-b|s-c"];

    expect(handlers["crossmsg:threads-deleted"]).toBeTypeOf("function");
    handlers["crossmsg:threads-deleted"]({ thread_ids: ["t1"] });
    await flush();

    expect(invokeCalls).toContain("cross_session_list_threads");
    expect(invokeCalls).toContain("cross_session_conversations");
    expect(invokeCalls).toContain("cross_session_unread_counts");
    expect(store.get(crossSessionActiveConversationMapAtom)).toEqual({ "s-b": "s-b|s-c" });
    unlisten.forEach((fn) => fn());
  });
});
