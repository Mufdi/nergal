import { describe, expect, it } from "vitest";
import { paneFrameClass, paneFrameDrawn, paneShowsAccent } from "@/components/terminal/paneFrameClass";
import paneSrc from "@/components/terminal/TerminalPane.tsx?raw";
import { paneLabel } from "./paneLabel";
import { paneLabelText } from "./paneLabelText";
import type { Pane } from "./paneLayout";

const accentArgs = { focused: true, zoneFocused: true, pulseEnabled: false, pulsing: false };

function labelOf(pane: Pane, name: string | null, over: { multiPane: boolean; fullscreen: boolean; accent: boolean }) {
  return paneLabel({
    text: paneLabelText(pane, name),
    frameDrawn: paneFrameDrawn(over.multiPane, over.fullscreen),
    accent: over.accent,
  });
}

describe("paneLabel", () => {
  it("shows the session name in the primary tone on the accent border", () => {
    expect(paneLabel({ text: "api", frameDrawn: true, accent: true })).toEqual({
      visible: true,
      text: "api",
      tone: "primary",
    });
  });

  it("Label is muted when another zone has focus", () => {
    expect(paneLabel({ text: "web", frameDrawn: true, accent: false })).toEqual({
      visible: true,
      text: "web",
      tone: "muted",
    });
  });

  it("Fullscreen single pane hides the label", () => {
    expect(paneLabel({ text: "api", frameDrawn: false, accent: true }).visible).toBe(false);
  });

  it.each([
    ["null", null],
    ["empty", ""],
  ])("is hidden for %s text", (_id, text) => {
    expect(paneLabel({ text, frameDrawn: true, accent: true }).visible).toBe(false);
  });
});

describe("pane label placement", () => {
  const panes: Pane[] = [
    { id: "p1", sessionId: "s1", size: 33 },
    { id: "p2", sessionId: "s2", size: 33 },
    { id: "p3", sessionId: "s3", size: 34 },
  ];

  it("Label shows on every pane of a split", () => {
    const names = ["api", "web", "docs"];

    const labels = panes.map((pane, i) => labelOf(pane, names[i], { multiPane: true, fullscreen: false, accent: false }));

    expect(labels.map((l) => l.text)).toEqual(names);
    expect(labels.every((l) => l.visible)).toBe(true);
  });

  it("Label shows on a single pane", () => {
    const label = labelOf(panes[0], "api", { multiPane: false, fullscreen: false, accent: true });

    expect(label).toMatchObject({ visible: true, text: "api" });
  });

  it("Focus moves the primary label", () => {
    const toneOf = (focused: boolean) =>
      paneLabel({ text: "x", frameDrawn: true, accent: paneShowsAccent({ ...accentArgs, focused }) }).tone;

    expect(toneOf(true)).toBe("primary");
    expect(toneOf(false)).toBe("muted");
  });

  it("Fullscreen with two panes keeps the label", () => {
    const label = labelOf(panes[1], "web", { multiPane: true, fullscreen: true, accent: true });

    expect(label).toMatchObject({ visible: true, text: "web" });
  });

  it("Long name truncates", () => {
    expect(paneSrc).toContain('className={cn("min-w-0 truncate", session && "ml-1.5")}');
    expect(paneSrc).toMatch(/<TooltipContent[^>]*>\s*\{label\.text\}/);
  });

  it("Terminal rows are not hidden", () => {
    const frame = paneFrameClass({ ...accentArgs, multiPane: true, fullscreen: false }).split(/\s+/);

    expect(frame).toContain("pt-4");
    expect(paneSrc).toContain("h-4 max-w-[calc(100%-1.5rem)]");
  });
});
