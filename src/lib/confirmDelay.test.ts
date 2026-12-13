import { describe, expect, it } from "vitest";
import { confirmDelayRemaining } from "@/lib/confirm";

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
