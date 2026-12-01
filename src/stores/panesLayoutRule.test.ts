import { describe, expect, it } from "vitest";
import { planReviewMayOpen, panesCollapseKey, shouldApplyPreset } from "./panesLayoutRule";

describe("panesCollapseKey", () => {
  it("uses the shared key with two or more panes", () => {
    expect(panesCollapseKey(2, "s1")).toBe("__panes__");
    expect(panesCollapseKey(3, null)).toBe("__panes__");
  });

  it("uses the session key with one pane", () => {
    expect(panesCollapseKey(1, "s1")).toBe("s1");
  });

  it("uses the no-session key with one empty pane", () => {
    expect(panesCollapseKey(1, null)).toBe("__no-session__");
  });
});

describe("shouldApplyPreset", () => {
  it("keeps the widths on a session change with two panes", () => {
    expect(shouldApplyPreset({ sessionChanged: true, presetChanged: false, paneCount: 2 })).toBe(false);
  });

  it("still applies a preset change inside the same session with two panes", () => {
    expect(shouldApplyPreset({ sessionChanged: false, presetChanged: true, paneCount: 2 })).toBe(true);
  });

  it("applies on a session change with one pane", () => {
    expect(shouldApplyPreset({ sessionChanged: true, presetChanged: false, paneCount: 1 })).toBe(true);
  });

  it("applies on a preset change with one pane", () => {
    expect(shouldApplyPreset({ sessionChanged: false, presetChanged: true, paneCount: 1 })).toBe(true);
  });

  it("does nothing when neither changed", () => {
    expect(shouldApplyPreset({ sessionChanged: false, presetChanged: false, paneCount: 1 })).toBe(false);
    expect(shouldApplyPreset({ sessionChanged: false, presetChanged: false, paneCount: 2 })).toBe(false);
  });
});

describe("planReviewMayOpen", () => {
  it("blocks the auto-open when the shared key holds a hide gesture", () => {
    expect(planReviewMayOpen({ __panes__: true }, "__panes__")).toBe(false);
  });

  it("blocks the auto-open when the session key holds a hide gesture", () => {
    expect(planReviewMayOpen({ s1: true }, "s1")).toBe(false);
  });

  it("allows the auto-open without a gesture or with an open panel", () => {
    expect(planReviewMayOpen({}, "s1")).toBe(true);
    expect(planReviewMayOpen({ __panes__: false }, "__panes__")).toBe(true);
  });
});
