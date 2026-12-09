import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve([])),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import { crossSessionBlinkAtom, setupCrossSessionListeners } from "@/stores/crossSession";
import { configAtom } from "@/stores/config";

describe("blink teardown", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(1_000_000);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("resets the blink atom to empty when the listeners are torn down", async () => {
    const store = createStore();
    store.set(configAtom, { ...store.get(configAtom), cross_session: { enabled: true } } as never);
    const unlisteners = await setupCrossSessionListeners(store);
    handlers["crossmsg:new"]({ thread_id: "t1", participants: ["A", "B"] });
    expect(Object.keys(store.get(crossSessionBlinkAtom))).toContain("A|B");

    for (const unlisten of unlisteners) unlisten();

    expect(store.get(crossSessionBlinkAtom)).toEqual({});
  });
});
