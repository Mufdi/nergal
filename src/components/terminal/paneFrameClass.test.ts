import { describe, expect, it } from "vitest";
import { paneFrameClass, paneFrameDrawn, paneShowsAccent } from "./paneFrameClass";

const base = {
  focused: true,
  zoneFocused: true,
  pulseEnabled: false,
  pulsing: false,
  multiPane: false,
  fullscreen: false,
};

const tokens = (args: Parameters<typeof paneFrameClass>[0]) =>
  paneFrameClass(args).split(/\s+/).filter(Boolean);

describe("paneFrameClass", () => {
  it("renders today's frame for a single pane with the terminal zone focused", () => {
    expect(new Set(tokens(base))).toEqual(
      new Set([
        "rounded-lg",
        "border-2",
        "border-primary",
        "bg-terminal-surface",
        "px-2",
        "pb-2",
        "pt-4",
        "nergal-panel-focus",
        "overflow-hidden",
      ]),
    );
  });

  it("shows the halo only on the focused pane", () => {
    const focused = tokens({ ...base, multiPane: true });
    const other = tokens({ ...base, multiPane: true, focused: false });
    expect(focused).toContain("border-primary");
    expect(focused).not.toContain("border-border");
    expect(other).toContain("border-border");
    expect(other).not.toContain("border-primary");
  });

  it("shows no halo on any pane when another zone has focus", () => {
    for (const focused of [true, false]) {
      const t = tokens({ ...base, multiPane: true, focused, zoneFocused: false });
      expect(t).toContain("border-border");
      expect(t).not.toContain("border-primary");
    }
  });

  it("uses the accent only while pulsing when the pulse setting is on", () => {
    expect(tokens({ ...base, pulseEnabled: true, pulsing: true })).toContain("border-primary");
    const idle = tokens({ ...base, pulseEnabled: true, pulsing: false });
    expect(idle).toContain("border-border");
    expect(idle).not.toContain("border-primary");
  });

  it("drops the border of a single pane in fullscreen", () => {
    const t = tokens({ ...base, fullscreen: true });
    expect(t).not.toContain("border-2");
    expect(t).not.toContain("border-primary");
    expect(t).not.toContain("border-border");
  });

  it("keeps the frames of two panes in fullscreen", () => {
    const focused = tokens({ ...base, multiPane: true, fullscreen: true });
    const other = tokens({ ...base, multiPane: true, fullscreen: true, focused: false });
    expect(focused).toContain("border-2");
    expect(focused).toContain("border-primary");
    expect(other).toContain("border-2");
    expect(other).toContain("border-border");
  });
});

describe("paneFrameDrawn", () => {
  it.each([
    ["single pane, windowed", false, false, true],
    ["single pane, fullscreen", false, true, false],
    ["two panes, windowed", true, false, true],
    ["two panes, fullscreen", true, true, true],
  ])("%s", (_id, multiPane, fullscreen, expected) => {
    expect(paneFrameDrawn(multiPane, fullscreen)).toBe(expected);
  });
});

describe("paneShowsAccent", () => {
  const accent = { focused: true, zoneFocused: true, pulseEnabled: false, pulsing: false };

  it.each([
    ["focused pane in the focused zone", accent, true],
    ["unfocused pane", { ...accent, focused: false }, false],
    ["another zone has focus", { ...accent, zoneFocused: false }, false],
    ["pulse on and pulsing", { ...accent, pulseEnabled: true, pulsing: true }, true],
    ["pulse on and idle", { ...accent, pulseEnabled: true, pulsing: false }, false],
  ])("%s", (_id, args, expected) => {
    expect(paneShowsAccent(args)).toBe(expected);
  });
});
