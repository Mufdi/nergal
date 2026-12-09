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
import { activePanelViewAtom, expandRightPanelAtom } from "@/stores/rightPanel";
import { configAtom } from "@/stores/config";

const START = 1_000_000;

async function setup() {
  const store = createStore();
  store.set(configAtom, { ...store.get(configAtom), cross_session: { enabled: true } } as never);
  const unlisteners = await setupCrossSessionListeners(store);
  return { store, unlisteners };
}

function message(participants = ["A", "B"]) {
  handlers["crossmsg:new"]({ thread_id: "t1", from: participants[0], to: participants[1], participants });
}

function blinking(store: ReturnType<typeof createStore>, key: string) {
  const expiry = store.get(crossSessionBlinkAtom)[key];
  return expiry !== undefined && expiry > Date.now();
}

describe("crossmsg:new blink", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(START);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("does not open or expand the right panel", async () => {
    const { store } = await setup();
    const view = store.get(activePanelViewAtom);
    const expand = store.get(expandRightPanelAtom);

    message();

    expect(store.get(activePanelViewAtom)).toBe(view);
    expect(store.get(expandRightPanelAtom)).toBe(expand);
  });

  it("does not switch a panel the user is on either", async () => {
    const { store } = await setup();
    store.set(activePanelViewAtom, "plan" as never);

    message();

    expect(store.get(activePanelViewAtom)).toBe("plan");
  });

  it("sets the blink for the conversation key with a 10 s expiry", async () => {
    const { store } = await setup();

    message();

    expect(store.get(crossSessionBlinkAtom)["A|B"]).toBe(START + 10000);
  });

  it("clears the blink after 10 s", async () => {
    const { store } = await setup();
    message();

    vi.advanceTimersByTime(10001);

    expect(blinking(store, "A|B")).toBe(false);
  });

  it("a second message at +8 s extends the blink to +18 s", async () => {
    const { store } = await setup();
    message();
    vi.advanceTimersByTime(8000);

    message();

    expect(store.get(crossSessionBlinkAtom)["A|B"]).toBe(START + 18000);
    vi.advanceTimersByTime(9000);
    expect(blinking(store, "A|B")).toBe(true);
    vi.advanceTimersByTime(1001);
    expect(blinking(store, "A|B")).toBe(false);
  });

  it("blinks conversations independently", async () => {
    const { store } = await setup();
    message(["A", "B"]);
    vi.advanceTimersByTime(8000);
    message(["A", "C"]);

    vi.advanceTimersByTime(2500);

    expect(blinking(store, "A|B")).toBe(false);
    expect(blinking(store, "A|C")).toBe(true);
  });

  it("teardown clears pending timers", async () => {
    const { unlisteners } = await setup();
    message();
    expect(vi.getTimerCount()).toBeGreaterThan(0);

    for (const unlisten of unlisteners) unlisten();

    expect(vi.getTimerCount()).toBe(0);
  });
});
