import { describe, expect, it } from "vitest";
import { gateQueueChange } from "./gateFocus";

describe("worktree gate queue changes", () => {
  it("a new request does not take the keyboard or hand it back", () => {
    expect(gateQueueChange({ previous: 0, count: 1, gateFocused: false })).toEqual({
      focusTerminal: false,
      releaseGate: false,
    });
  });

  it("an emptied queue hands the keyboard back only when the gate held it", () => {
    expect(gateQueueChange({ previous: 1, count: 0, gateFocused: true })).toEqual({
      focusTerminal: true,
      releaseGate: true,
    });
    expect(gateQueueChange({ previous: 1, count: 0, gateFocused: false })).toEqual({
      focusTerminal: false,
      releaseGate: true,
    });
  });
});
