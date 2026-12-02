import { describe, expect, it, vi } from "vitest";
import { createRestoreFocusClaim } from "./restoreFocusClaim";

function setup(dialogOpen = false) {
  const deps = { setZone: vi.fn(), focusSession: vi.fn(), dialogOpen: vi.fn(() => dialogOpen) };
  return { deps, claim: createRestoreFocusClaim(deps) };
}

describe("restore focus claim", () => {
  it("focuses the restored pane's terminal once its terminal is ready", () => {
    const { claim, deps } = setup();
    claim.arm("s1");
    claim.terminalReady("s1");
    expect(deps.setZone).toHaveBeenCalledWith("terminal");
    expect(deps.focusSession).toHaveBeenCalledWith("s1");
  });

  it("does nothing before the terminal is ready", () => {
    const { claim, deps } = setup();
    claim.arm("s1");
    expect(deps.setZone).not.toHaveBeenCalled();
    expect(deps.focusSession).not.toHaveBeenCalled();
  });

  it("ignores the readiness of a session that is not the focused restored one", () => {
    const { claim, deps } = setup();
    claim.arm("s1");
    claim.terminalReady("s2");
    expect(deps.focusSession).not.toHaveBeenCalled();
    claim.terminalReady("s1");
    expect(deps.focusSession).toHaveBeenCalledWith("s1");
  });

  it("is spent after being honored once", () => {
    const { claim, deps } = setup();
    claim.arm("s1");
    claim.terminalReady("s1");
    claim.terminalReady("s1");
    expect(deps.focusSession).toHaveBeenCalledTimes(1);
  });

  it("is cancelled by user input before the terminal is ready", () => {
    const { claim, deps } = setup();
    claim.arm("s1");
    claim.cancel();
    claim.terminalReady("s1");
    expect(deps.setZone).not.toHaveBeenCalled();
    expect(deps.focusSession).not.toHaveBeenCalled();
  });

  it("is dropped when a dialog is open at the moment the terminal is ready", () => {
    const { claim, deps } = setup(true);
    claim.arm("s1");
    claim.terminalReady("s1");
    expect(deps.setZone).not.toHaveBeenCalled();
    expect(deps.focusSession).not.toHaveBeenCalled();
    expect(claim.isArmed()).toBe(false);
  });

  it("reports whether a claim is pending", () => {
    const { claim } = setup();
    expect(claim.isArmed()).toBe(false);
    claim.arm("s1");
    expect(claim.isArmed()).toBe(true);
    claim.cancel();
    expect(claim.isArmed()).toBe(false);
  });

  it("lets a later arm replace the previous claim", () => {
    const { claim, deps } = setup();
    claim.arm("s1");
    claim.arm("s2");
    claim.terminalReady("s1");
    expect(deps.focusSession).not.toHaveBeenCalled();
    claim.terminalReady("s2");
    expect(deps.focusSession).toHaveBeenCalledWith("s2");
  });
});
