import { describe, expect, it } from "vitest";
import { advance, normalizeDelay, rebase } from "./gifClock";

const DELAYS = [100, 200, 300];

describe("gifClock", () => {
  it("advances through the frames and moves due by the delay of the frame shown", () => {
    const first = advance({ frame: 0, due: 100 }, DELAYS, 100);
    const second = advance(first, DELAYS, 300);
    const third = advance(second, DELAYS, 600);

    expect(first).toEqual({ frame: 1, due: 300 });
    expect(second).toEqual({ frame: 2, due: 600 });
    expect(third).toEqual({ frame: 0, due: 700 });
  });

  it("a late tick is due now instead of owing the missed frames", () => {
    expect(advance({ frame: 0, due: 100 }, DELAYS, 5000)).toEqual({ frame: 1, due: 5000 });
  });

  it("rebase keeps the frame and waits one delay of that frame from now", () => {
    expect(rebase({ frame: 2, due: 900 }, DELAYS, 5000)).toEqual({ frame: 2, due: 5300 });
  });

  it.each([
    ["zero", 0, 100],
    ["one", 1, 100],
    ["ten", 10, 100],
    ["eleven", 11, 11],
    ["a normal delay", 250, 250],
  ])("normalizes a delay of %s", (_name, ms, want) => {
    expect(normalizeDelay(ms)).toBe(want);
  });
});
