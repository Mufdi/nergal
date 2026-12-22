import { describe, expect, it } from "vitest";
import { freeModeDisabled, nextAgentControl } from "@/lib/agentControlSwitches";

describe("freeModeDisabled", () => {
  it("Free mode is locked while agent control is off", () => {
    expect(freeModeDisabled({ enabled: false, free_mode: false })).toBe(true);
    expect(freeModeDisabled({ enabled: false, free_mode: true })).toBe(true);
  });

  it("Free mode is available while agent control is on", () => {
    expect(freeModeDisabled({ enabled: true, free_mode: false })).toBe(false);
  });
});

describe("nextAgentControl", () => {
  it("turning agent control off also turns free mode off, like the backend", () => {
    expect(nextAgentControl({ enabled: true, free_mode: true }, { enabled: false })).toEqual({
      enabled: false,
      free_mode: false,
    });
  });

  it("turning agent control back on does not revive free mode", () => {
    expect(nextAgentControl({ enabled: false, free_mode: true }, { enabled: true })).toEqual({
      enabled: true,
      free_mode: false,
    });
  });

  it("a free mode patch applies as given", () => {
    expect(nextAgentControl({ enabled: true, free_mode: false }, { free_mode: true })).toEqual({
      enabled: true,
      free_mode: true,
    });
  });
});
