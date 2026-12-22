import { describe, expect, it } from "vitest";
import { floatingCardIsOverlay } from "@/components/floating/floatingOverlay";
import { blockingOverlays, type OverlayCandidate } from "./overlayBlock";
import { BROWSER_FLOATING_PANEL_ID } from "./floatingPanelId";

const SLOT = { x: 112, y: 120, w: 1176, h: 708 };
const CARD = { x: 100, y: 40, w: 1200, h: 800 };

function card(floatingPanelId: string): OverlayCandidate {
  return { selector: "[data-nergal-overlay]", rect: CARD, insideSlot: false, floatingPanelId };
}

describe("The browser's own floating panel does not hide the page", () => {
  it("the exempt id is the one the geometry is stored under", () => {
    expect(BROWSER_FLOATING_PANEL_ID).toBe("browser-v4");
  });

  it("the browser card is not a blocking overlay", () => {
    expect(blockingOverlays([card("browser-v4")], SLOT)).toEqual([]);
    expect(blockingOverlays([card(BROWSER_FLOATING_PANEL_ID)], SLOT)).toEqual([]);
  });

  it("another floating card over the slot still blocks", () => {
    expect(blockingOverlays([card("scratchpad")], SLOT)).toHaveLength(1);
  });

  it("floatingCardIsOverlay exempts only the browser card", () => {
    expect(floatingCardIsOverlay("browser-v4")).toBe(false);
    expect(floatingCardIsOverlay(BROWSER_FLOATING_PANEL_ID)).toBe(false);
    expect(floatingCardIsOverlay("scratchpad")).toBe(true);
  });
});
