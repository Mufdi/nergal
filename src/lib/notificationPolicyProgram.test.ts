import { describe, expect, it } from "vitest";
import { shouldNotify } from "./notificationPolicy";

const lastSent = { "A:idle": 123 };

function decide(over: Partial<Parameters<typeof shouldNotify>[0]> = {}) {
  return shouldNotify({
    kind: "program",
    sessionId: "A",
    level: "waiting",
    focused: false,
    now: 1_000_000_000,
    lastSent,
    ...over,
  });
}

describe("shouldNotify kind program", () => {
  it("sends at levels waiting and all", () => {
    expect(decide({ level: "waiting" }).send).toBe(true);
    expect(decide({ level: "all" }).send).toBe(true);
  });

  it("drops at level none", () => {
    expect(decide({ level: "none" }).send).toBe(false);
  });

  it("drops while the window is focused", () => {
    expect(decide({ focused: true }).send).toBe(false);
  });

  it("never writes lastSent, so the idle and info windows stay untouched", () => {
    expect(decide().lastSent).toBe(lastSent);
  });
});
