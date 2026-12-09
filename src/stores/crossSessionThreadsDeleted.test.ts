import { describe, it, expect, vi } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const invokeCalls = vi.hoisted(() => [] as string[]);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn((cmd: string) => {
    invokeCalls.push(cmd);
    return Promise.resolve(cmd === "cross_session_unread_counts" ? {} : []);
  }),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import { crossSessionActiveThreadMapAtom, setupCrossSessionListeners } from "@/stores/crossSession";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("crossmsg:threads-deleted", () => {
  it("reloads threads and unread counts and prunes only the deleted thread from the open-thread map", async () => {
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    store.set(crossSessionActiveThreadMapAtom, { "s-a": "t1", "s-b": "t2", "s-c": "t1" });
    invokeCalls.length = 0;

    expect(handlers["crossmsg:threads-deleted"]).toBeTypeOf("function");
    handlers["crossmsg:threads-deleted"]({ thread_ids: ["t1"] });
    await flush();

    expect(invokeCalls).toContain("cross_session_list_threads");
    expect(invokeCalls).toContain("cross_session_unread_counts");
    expect(store.get(crossSessionActiveThreadMapAtom)).toEqual({ "s-b": "t2" });
    unlisten.forEach((fn) => fn());
  });
});
