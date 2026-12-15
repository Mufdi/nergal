import { describe, expect, it } from "vitest";
import { applyPlanDecided } from "@/stores/planReady";

describe("applyPlanDecided", () => {
  it("Plan panel follows a ctl approval", () => {
    expect(applyPlanDecided("pending_review", true)).toBe("idle");
  });

  it("Plan panel follows a ctl rejection", () => {
    expect(applyPlanDecided("pending_review", false)).toBe("submitted");
  });
});
