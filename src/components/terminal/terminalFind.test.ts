import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ScrollOutcome, SearchResult } from "@/lib/types";
import { FindController, type FindView } from "./terminalFind";

const MATCH_ROWS = [10, 20, 30];

interface Call {
  args: Record<string, unknown>;
  respond(value: unknown): void;
}

function resultFor(view: FindView): SearchResult {
  return {
    matches: MATCH_ROWS.map((stableRow) => ({ segments: [{ stableRow, startCol: 0, endCol: 1 }] })),
    truncated: false,
    altScreen: view.isAltScreen,
    epoch: view.reflowEpoch,
  };
}

function setup(options: { hold?: boolean } = {}) {
  const h = {
    view: { viewportTop: 100, rows: 5, reflowEpoch: 0, isAltScreen: false } as FindView,
    hold: options.hold ?? false,
    nextScroll: null as ScrollOutcome | null,
    registered: true,
    barFocused: false,
    searches: [] as Call[],
    scrolls: [] as Call[],
    onChange: vi.fn(),
    focusInputElement: vi.fn(),
  };
  const invoke = vi.fn((command: string, args: Record<string, unknown>) => {
    return new Promise((resolve) => {
      const list = command === "terminal_search" ? h.searches : h.scrolls;
      const call: Call = { args, respond: resolve };
      list.push(call);
      if (!h.hold) {
        const scrollAnswer = h.nextScroll ?? "scrolled";
        h.nextScroll = null;
        call.respond(command === "terminal_search" ? resultFor(h.view) : scrollAnswer);
      }
    });
  });
  const controller = new FindController({
    sessionId: "s1",
    invoke,
    isBarFocused: () => h.barFocused,
    isRegistered: () => h.registered,
    onChange: h.onChange,
    focusInputElement: h.focusInputElement,
  });
  controller.setView(h.view);
  controller.open();
  return { h, controller, invoke };
}

async function settle(ms = 0) {
  await vi.advanceTimersByTimeAsync(ms);
}

async function typeAndSearch(controller: FindController, query: string) {
  controller.setQuery(query);
  await settle(150);
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("search", () => {
  it("debounces typing into one search and scrolls to the match it picks", async () => {
    const { h, controller } = setup();
    controller.setQuery("a");
    await settle(100);
    controller.setQuery("ab");
    await settle(149);
    expect(h.searches).toHaveLength(0);
    await settle(1);

    expect(h.searches).toHaveLength(1);
    expect(h.searches[0].args).toMatchObject({ sessionId: "s1", query: "ab", caseSensitive: false });
    expect(h.scrolls).toHaveLength(1);
    expect(h.scrolls[0].args).toMatchObject({ sessionId: "s1", stableRow: 30, epoch: 0 });
  });

  it("Enter during a pending debounce searches at once and does not step again", async () => {
    const { h, controller } = setup();
    controller.setQuery("ab");
    controller.enter(false);
    await settle(0);
    await settle(300);

    expect(h.searches).toHaveLength(1);
    expect(h.scrolls).toHaveLength(1);
    expect(h.scrolls[0].args).toMatchObject({ stableRow: 30 });
  });

  it("steps with Enter and Shift+Enter on a usable snapshot without searching again", async () => {
    const { h, controller } = setup();
    await typeAndSearch(controller, "ab");
    expect(controller.counter()).toBe("3 of 3");

    controller.enter(false);
    await settle();
    expect(h.scrolls[1].args).toMatchObject({ stableRow: 10, epoch: 0 });
    expect(controller.counter()).toBe("1 of 3");

    controller.enter(true);
    await settle();
    expect(h.scrolls[2].args).toMatchObject({ stableRow: 30 });
    expect(h.searches).toHaveLength(1);
  });

  it("searches with the case toggle", async () => {
    const { h, controller } = setup();
    await typeAndSearch(controller, "ab");
    controller.setCaseSensitive(true);
    await settle(150);

    expect(h.searches).toHaveLength(2);
    expect(h.searches[1].args).toMatchObject({ query: "ab", caseSensitive: true });
  });
});

describe("staleness", () => {
  it.each([
    { name: "a reflow epoch change", view: { reflowEpoch: 1 } },
    { name: "two epoch changes that restore the same cols", view: { reflowEpoch: 2 } },
    { name: "a switch to the alt screen", view: { isAltScreen: true } },
  ])("$name hides highlights, keeps the counter and re-searches only on Enter", async ({ view }) => {
    const { h, controller } = setup();
    await typeAndSearch(controller, "ab");
    h.view = { ...h.view, viewportTop: 28 };
    controller.setView(h.view);
    expect(controller.segments().length).toBeGreaterThan(0);

    h.view = { ...h.view, ...view };
    controller.setView(h.view);
    await settle(1000);
    expect(controller.segments()).toEqual([]);
    expect(controller.counter()).toBe("3 of 3");
    expect(h.searches).toHaveLength(1);

    controller.enter(false);
    await settle();
    expect(h.searches).toHaveLength(2);
    expect(h.scrolls).toHaveLength(2);
    expect(h.scrolls[1].args).toMatchObject({ stableRow: 30, epoch: h.view.reflowEpoch });
  });

  it("treats a stale answer from the scroll command like a stale snapshot", async () => {
    const { h, controller } = setup();
    await typeAndSearch(controller, "ab");
    h.nextScroll = "stale";
    controller.enter(false);
    await settle();

    expect(h.searches).toHaveLength(2);
    expect(h.scrolls[h.scrolls.length - 1].args).toMatchObject({ stableRow: 30 });
  });

  it("Enter with a different draft while a search is in flight scrolls once, on arrival", async () => {
    const { h, controller } = setup({ hold: true });
    await typeAndSearch(controller, "ab");
    controller.enter(false);
    await settle();

    expect(h.searches).toHaveLength(1);
    expect(h.scrolls).toHaveLength(0);

    h.searches[0].respond(resultFor(h.view));
    await settle();
    expect(h.scrolls).toHaveLength(1);
    expect(h.scrolls[0].args).toMatchObject({ stableRow: 30 });
  });

  it("an unavailable scroll advances the index, repaints and neither retries nor searches", async () => {
    const { h, controller } = setup();
    await typeAndSearch(controller, "ab");
    h.nextScroll = "unavailable";
    h.onChange.mockClear();
    controller.enter(false);
    await settle(500);

    expect(controller.counter()).toBe("1 of 3");
    expect(h.onChange).toHaveBeenCalled();
    expect(h.scrolls).toHaveLength(2);
    expect(h.searches).toHaveLength(1);
  });
});

describe("single flight", () => {
  it("queues one request, lets the latest replace it and ignores the superseded response", async () => {
    const { h, controller } = setup({ hold: true });
    await typeAndSearch(controller, "a");
    await typeAndSearch(controller, "b");
    await typeAndSearch(controller, "c");
    expect(h.searches).toHaveLength(1);

    h.searches[0].respond(resultFor(h.view));
    await settle();
    expect(h.searches).toHaveLength(2);
    expect(h.searches[1].args).toMatchObject({ query: "c" });
    expect(h.scrolls).toHaveLength(0);

    h.searches[1].respond(resultFor(h.view));
    await settle();
    expect(h.scrolls).toHaveLength(1);
    expect(controller.getSnapshot()?.query).toBe("c");
  });

  it("ignores a response after close or after the entry is unregistered", async () => {
    const closed = setup({ hold: true });
    await typeAndSearch(closed.controller, "ab");
    closed.controller.close();
    closed.h.searches[0].respond(resultFor(closed.h.view));
    await settle();
    expect(closed.controller.getSnapshot()).toBeNull();
    expect(closed.h.scrolls).toHaveLength(0);

    const gone = setup({ hold: true });
    await typeAndSearch(gone.controller, "ab");
    gone.h.registered = false;
    gone.h.searches[0].respond(resultFor(gone.h.view));
    await settle();
    expect(gone.controller.getSnapshot()).toBeNull();
    expect(gone.h.scrolls).toHaveLength(0);
  });

  it("closing clears the snapshot and drops the queued request", async () => {
    const { h, controller } = setup({ hold: true });
    await typeAndSearch(controller, "a");
    await typeAndSearch(controller, "b");
    controller.close();
    h.searches[0].respond(resultFor(h.view));
    await settle(500);

    expect(h.searches).toHaveLength(1);
    expect(controller.getSnapshot()).toBeNull();
  });
});

function seeded(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

describe("snapshot invariant", () => {
  it("appended output never changes matches, counter, current index or invoke calls until Enter", async () => {
    const random = seeded(20261209);
    for (let run = 0; run < 200; run += 1) {
      const { h, controller, invoke } = setup();
      await typeAndSearch(controller, "ab");

      const before = {
        matches: JSON.stringify(controller.matches()),
        counter: controller.counter(),
        current: controller.getSnapshot()?.current,
        calls: invoke.mock.calls.length,
      };

      expect(before.counter).toBe("3 of 3");

      const updates = 1 + Math.floor(random() * 20);
      for (let i = 0; i < updates; i += 1) {
        h.view = { ...h.view, viewportTop: h.view.viewportTop + Math.floor(random() * 4) };
        controller.setView(h.view);
        await settle(Math.floor(random() * 400));
      }
      await settle(1000);

      expect(
        {
          matches: JSON.stringify(controller.matches()),
          counter: controller.counter(),
          current: controller.getSnapshot()?.current,
          calls: invoke.mock.calls.length,
        },
        `run ${run}`,
      ).toEqual(before);
    }
  });
});

describe("focus", () => {
  it("owns focus right after open and gives it up once the pending window passed", async () => {
    const { controller } = setup();
    expect(controller.findOwnsFocus()).toBe(true);
    await settle(301);
    expect(controller.findOwnsFocus()).toBe(false);
  });

  it("owns focus while any element of the bar is focused, not only the input", async () => {
    const { h, controller } = setup();
    await settle(301);
    h.barFocused = true;
    expect(controller.findOwnsFocus()).toBe(true);
  });

  it("a bar mousedown opens a 300 ms pending window before any element has focus", async () => {
    const { controller } = setup();
    await settle(301);
    controller.requestFocus();

    expect(controller.findOwnsFocus()).toBe(true);
    await settle(299);
    expect(controller.findOwnsFocus()).toBe(true);
    await settle(2);
    expect(controller.findOwnsFocus()).toBe(false);
  });

  it("a hidden entry that never got a blur holds no guard once the window passed", async () => {
    const { h, controller } = setup();
    h.barFocused = true;
    expect(controller.findOwnsFocus()).toBe(true);
    h.barFocused = false;
    await settle(301);
    expect(controller.findOwnsFocus()).toBe(false);
  });

  it("releaseFocus clears a pending window at once", () => {
    const { controller } = setup();
    controller.releaseFocus();
    expect(controller.findOwnsFocus()).toBe(false);
  });

  it("focusInput focuses the input without searching or resetting state", async () => {
    const { h, controller, invoke } = setup();
    await typeAndSearch(controller, "ab");
    const calls = invoke.mock.calls.length;
    h.focusInputElement.mockClear();

    controller.focusInput();

    expect(h.focusInputElement).toHaveBeenCalledTimes(1);
    expect(invoke.mock.calls.length).toBe(calls);
    expect(controller.getSnapshot()?.query).toBe("ab");
  });

  it("opening an already open bar focuses the input and keeps its state", async () => {
    const { h, controller, invoke } = setup();
    await typeAndSearch(controller, "ab");
    const calls = invoke.mock.calls.length;
    h.focusInputElement.mockClear();

    controller.open();

    expect(h.focusInputElement).toHaveBeenCalledTimes(1);
    expect(invoke.mock.calls.length).toBe(calls);
    expect(controller.getSnapshot()?.query).toBe("ab");
  });
});
