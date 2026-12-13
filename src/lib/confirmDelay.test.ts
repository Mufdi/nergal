import { describe, expect, it } from "vitest";
import { confirmDelayRemaining, confirmLocked } from "@/lib/confirm";

describe("confirmDelayRemaining", () => {
  it("keeps Allow locked for the delay a dialog asked for", () => {
    expect(confirmDelayRemaining({ title: "t", confirmDelayMs: 700 }, 1000, 1200)).toBe(500);
  });

  it("unlocks once the delay has passed", () => {
    expect(confirmDelayRemaining({ title: "t", confirmDelayMs: 700 }, 1000, 1700)).toBe(0);
    expect(confirmDelayRemaining({ title: "t", confirmDelayMs: 700 }, 1000, 5000)).toBe(0);
  });

  it("a dialog without a delay is never locked", () => {
    expect(confirmDelayRemaining({ title: "t" }, 1000, 1000)).toBe(0);
  });
});

describe("confirmLocked", () => {
  it("is locked on the very first render, before any timer tick", () => {
    expect(confirmLocked({ title: "t", confirmDelayMs: 700 }, 5000, 5000)).toBe(true);
  });

  it("stays locked when the clock state is older than the dialog that just appeared", () => {
    expect(confirmLocked({ title: "t", confirmDelayMs: 700 }, 5000, 4000)).toBe(true);
  });

  it("unlocks after the delay and never locks a dialog without one", () => {
    expect(confirmLocked({ title: "t", confirmDelayMs: 700 }, 5000, 5700)).toBe(false);
    expect(confirmLocked({ title: "t" }, 5000, 5000)).toBe(false);
  });
});
