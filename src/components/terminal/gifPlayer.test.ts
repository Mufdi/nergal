import { describe, expect, it } from "vitest";
import { createGifPlayer } from "./gifPlayer";

const HASH = "a".repeat(64);
const OTHER = "b".repeat(64);
const DELAYS = [100, 200, 300];

function fakeClock() {
  let now = 0;
  let nextId = 1;
  const timers = new Map<number, { at: number; fn: () => void }>();
  return {
    now: () => now,
    setTimeout: (fn: () => void, ms: number) => {
      const id = nextId++;
      timers.set(id, { at: now + ms, fn });
      return id;
    },
    clearTimeout: (id: number) => {
      timers.delete(id);
    },
    pending: () => timers.size,
    advanceTo(target: number) {
      for (;;) {
        const next = [...timers.entries()]
          .filter(([, t]) => t.at <= target)
          .sort((a, b) => a[1].at - b[1].at)[0];
        if (!next) break;
        timers.delete(next[0]);
        now = next[1].at;
        next[1].fn();
      }
      now = target;
    },
  };
}

function setup(delays = DELAYS) {
  const clock = fakeClock();
  const state = { run: true };
  const shown: { at: number; hash: string; frame: number }[] = [];
  const holder: { player?: ReturnType<typeof createGifPlayer>; restartOnFrame: boolean } = {
    restartOnFrame: false,
  };
  const player = createGifPlayer({
    now: clock.now,
    setTimeout: clock.setTimeout,
    clearTimeout: clock.clearTimeout,
    shouldRun: () => state.run,
    onFrame: (hash) => {
      shown.push({ at: clock.now(), hash, frame: holder.player?.frameOf(hash) ?? -1 });
      if (holder.restartOnFrame) holder.player?.start(hash, delays);
    },
  });
  holder.player = player;
  return { clock, state, shown, player, holder };
}

describe("gifPlayer", () => {
  it("shows each frame after the delay of the frame before it and loops", () => {
    const t = setup();
    t.player.start(HASH, DELAYS);

    t.clock.advanceTo(650);

    expect(t.shown).toEqual([
      { at: 100, hash: HASH, frame: 1 },
      { at: 300, hash: HASH, frame: 2 },
      { at: 600, hash: HASH, frame: 0 },
    ]);
  });

  it("start while a timer is pending, or from inside onFrame, keeps one timer", () => {
    const t = setup();
    t.holder.restartOnFrame = true;

    t.player.start(HASH, DELAYS);
    t.player.start(HASH, DELAYS);
    expect(t.clock.pending()).toBe(1);

    t.clock.advanceTo(100);
    expect(t.shown).toHaveLength(1);
    expect(t.clock.pending()).toBe(1);
  });

  it("a pause does not burst frames: resume waits one delay and shows one frame", () => {
    const t = setup([100, 100]);
    t.player.start(HASH, [100, 100]);
    t.clock.advanceTo(150);
    t.player.stop(HASH);

    t.clock.advanceTo(5150);
    t.player.start(HASH, [100, 100]);

    expect(t.shown).toHaveLength(1);
    t.clock.advanceTo(5249);
    expect(t.shown).toHaveLength(1);
    t.clock.advanceTo(5250);
    expect(t.shown.map((s) => [s.at, s.frame])).toEqual([
      [100, 1],
      [5250, 0],
    ]);
  });

  it("stops the hash when it is no longer allowed to run and resumes on the same frame", () => {
    const t = setup();
    t.player.start(HASH, DELAYS);
    t.clock.advanceTo(100);
    expect(t.player.frameOf(HASH)).toBe(1);

    t.state.run = false;
    t.clock.advanceTo(300);
    expect(t.shown).toHaveLength(1);
    expect(t.clock.pending()).toBe(0);
    expect(t.player.frameOf(HASH)).toBe(1);

    t.state.run = true;
    t.player.start(HASH, DELAYS);
    t.clock.advanceTo(300 + 200);
    expect(t.shown[t.shown.length - 1]).toEqual({ at: 500, hash: HASH, frame: 2 });
  });

  it("forget clears the timer and the frame position", () => {
    const t = setup();
    t.player.start(HASH, DELAYS);
    t.clock.advanceTo(300);
    expect(t.player.frameOf(HASH)).toBe(2);

    t.player.forget(HASH);

    expect(t.clock.pending()).toBe(0);
    expect(t.player.frameOf(HASH)).toBe(0);
  });

  it("stopAll leaves no pending timer for any hash", () => {
    const t = setup();
    t.player.start(HASH, DELAYS);
    t.player.start(OTHER, DELAYS);
    expect(t.clock.pending()).toBe(2);

    t.player.stopAll();

    expect(t.clock.pending()).toBe(0);
  });
});
