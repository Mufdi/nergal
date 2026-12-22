import { describe, expect, it } from "vitest";
import { tabCycleTarget } from "./tabCycle";

describe("Ctrl+Tab in the browser chrome cycles the browser tabs", () => {
  it("panel zone with chrome focus and two tabs cycles the browser", () => {
    expect(tabCycleTarget("panel", true, 2)).toBe("browser");
  });
  it("a single browser tab falls back to the panel tabs", () => {
    expect(tabCycleTarget("panel", true, 1)).toBe("panel");
  });
  it("panel zone without chrome focus cycles the panel", () => {
    expect(tabCycleTarget("panel", false, 3)).toBe("panel");
  });
  it("quake zone wins", () => {
    expect(tabCycleTarget("quake", true, 3)).toBe("quake");
  });
  it("other zones cycle sessions", () => {
    expect(tabCycleTarget("terminal", true, 3)).toBe("session");
  });
});
