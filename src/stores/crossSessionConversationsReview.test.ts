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

import { setupCrossSessionListeners } from "@/stores/crossSession";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("crossmsg:human-seen", () => {
  it("an empty thread_ids payload does not trigger a refresh", async () => {
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    invokeCalls.length = 0;

    expect(handlers["crossmsg:human-seen"]).toBeTypeOf("function");
    handlers["crossmsg:human-seen"]({ thread_ids: [] });
    await flush();

    expect(invokeCalls).toEqual([]);
    unlisten.forEach((fn) => fn());
  });

  it("a payload with changed threads still refreshes", async () => {
    const store = createStore();
    const unlisten = await setupCrossSessionListeners(store);
    await flush();
    invokeCalls.length = 0;

    handlers["crossmsg:human-seen"]({ thread_ids: ["t1"] });
    await flush();

    expect(invokeCalls).toContain("cross_session_conversations");
    unlisten.forEach((fn) => fn());
  });
});
