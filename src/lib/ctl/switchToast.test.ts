import { describe, it, expect } from "vitest";
import { switchChangedMessage } from "@/lib/ctl/switchToast";

const ev = (was_enabled: boolean, was_free_mode: boolean, enabled: boolean, free_mode: boolean) => ({
  caller_label: "api-fix",
  was_enabled,
  was_free_mode,
  enabled,
  free_mode,
});

describe("switchChangedMessage", () => {
  it("names agent control when it was turned on", () => {
    expect(switchChangedMessage(ev(false, false, true, false))).toBe("Agent control enabled");
  });

  it("turning free mode off with control on names free mode, not agent control", () => {
    expect(switchChangedMessage(ev(true, true, true, false))).toBe("Free mode disabled");
  });

  it("turning agent control on with a stored free mode already set names agent control only", () => {
    expect(switchChangedMessage(ev(false, true, true, false))).toBe("Agent control enabled");
  });

  it("turning free mode on names free mode", () => {
    expect(switchChangedMessage(ev(true, false, true, true))).toBe("Free mode enabled");
  });

  it("turning both on in one call names both", () => {
    expect(switchChangedMessage(ev(false, false, true, true))).toBe("Agent control and free mode enabled");
  });

  it("turning agent control off names agent control", () => {
    expect(switchChangedMessage(ev(true, true, false, true))).toBe("Agent control disabled");
  });
});
