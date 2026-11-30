import { describe, expect, it, vi } from "vitest";
import { createGifPlayer, MIN_TICK_MS } from "./gifPlayer";

const HASH = "a".repeat(64);

function harness(opts: { shouldRun?: () => boolean; onFrame?: () => void } = {}) {
  let now = 0;
  let nextId = 1;
  const timers = new Map<number, { at: number; fn: () => void }>();
  const ticks: { at: number; frame: number }[] = [];
  const holder: { player?: ReturnType<typeof createGifPlayer> } = {};
  holder.player = createGifPlayer({
    now: () => now,
    setTimeout: (fn, ms) => {
      const id = nextId++;
      timers.set(id, { at: now + ms, fn });
      return id;
    },
    clearTimeout: (id) => void timers.delete(id),
    shouldRun: opts.shouldRun ?? (() => true),
    onFrame: () => {
      ticks.push({ at: now, frame: holder.player!.frameOf(HASH) });
      opts.onFrame?.();
    },
  });
  return {
    player: holder.player,
    ticks,
    pending: () => timers.size,
    advanceTo(target: number) {
      for (;;) {
        const next = [...timers.entries()].filter(([, t]) => t.at <= target).sort((a, b) => a[1].at - b[1].at)[0];
        if (!next) break;
        timers.delete(next[0]);
        now = next[1].at;
        next[1].fn();
      }
      now = target;
    },
  };
}

describe("gifPlayer tick ceiling", () => {
  it("ticks a 20 ms GIF no more often than every MIN_TICK_MS and lands on the frame elapsed time dictates", () => {
    const h = harness();
    h.player.start(HASH, [20, 20, 20, 20]);
    h.advanceTo(400);

    for (let i = 1; i < h.ticks.length; i++) {
      expect(h.ticks[i].at - h.ticks[i - 1].at).toBeGreaterThanOrEqual(MIN_TICK_MS);
    }
    const last = h.ticks[h.ticks.length - 1];
    expect(last.frame).toBe(Math.floor(last.at / 20) % 4);
  });

  it("stops the hash and warns when shouldRun throws", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const h = harness({
      shouldRun: () => {
        throw new Error("boom");
      },
    });
    h.player.start(HASH, [100, 100]);
    h.advanceTo(500);
    expect(warn).toHaveBeenCalledTimes(1);
    expect(h.pending()).toBe(0);
    warn.mockRestore();
  });

  it("stops the hash and warns when onFrame throws", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const h = harness({
      onFrame: () => {
        throw new Error("boom");
      },
    });
    h.player.start(HASH, [100, 100]);
    h.advanceTo(500);
    expect(warn).toHaveBeenCalledTimes(1);
    expect(h.pending()).toBe(0);
    warn.mockRestore();
  });
});
