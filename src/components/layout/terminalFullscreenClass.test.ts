import { describe, expect, it } from "vitest";
import dialogSrc from "@/components/ui/dialog.tsx?raw";
import quakeSrc from "@/components/quake/QuakeTerminal.tsx?raw";
import { TERMINAL_FULLSCREEN_CLASS } from "./terminalFullscreenClass";

function zLayer(classes: string): number {
  const match = classes.match(/(?:^|\s)z-(?:\[(\d+)\]|(\d+))(?:\s|$)/);
  if (!match) throw new Error(`no z layer in "${classes}"`);
  return Number(match[1] ?? match[2]);
}

function dialogPopupLayer(): number {
  const popup = dialogSrc.match(/"nergal-glow fixed inset-0 (z-(?:\[\d+\]|\d+)) /);
  if (!popup) throw new Error("dialog popup class not found in ui/dialog.tsx");
  return zLayer(popup[1]);
}

function quakeLayer(): number {
  const quake = quakeSrc.match(/quake-overlay[^`]* (z-(?:\[\d+\]|\d+)) /);
  if (!quake) throw new Error("quake overlay class not found in QuakeTerminal.tsx");
  return zLayer(quake[1]);
}

describe("The dialog shows over the fullscreen terminal", () => {
  it("puts the fullscreen terminal below the dialog layer", () => {
    expect(zLayer(TERMINAL_FULLSCREEN_CLASS)).toBeLessThan(dialogPopupLayer());
  });

  it("keeps the fullscreen terminal above the quake overlay", () => {
    expect(zLayer(TERMINAL_FULLSCREEN_CLASS)).toBeGreaterThan(quakeLayer());
  });

  it("still covers the window", () => {
    const tokens = TERMINAL_FULLSCREEN_CLASS.split(/\s+/);
    expect(tokens).toEqual(expect.arrayContaining(["fixed", "inset-0", "bg-terminal-surface"]));
  });
});
