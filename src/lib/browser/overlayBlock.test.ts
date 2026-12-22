import { describe, expect, it } from "vitest";
import type { Rect } from "./childState";
import {
  blockingOverlays,
  OVERLAY_SELECTORS,
  rectsIntersect,
  type OverlayCandidate,
} from "./overlayBlock";
import { BROWSER_FLOATING_PANEL_ID } from "./floatingPanelId";
import workspaceSrc from "@/components/layout/Workspace.tsx?raw";
import quakeSrc from "@/components/quake/QuakeTerminal.tsx?raw";
import tabBarSrc from "@/components/ui/TabBar.tsx?raw";
import topBarSrc from "@/components/layout/TopBar.tsx?raw";

const SLOT: Rect = { x: 600, y: 80, w: 500, h: 700 };
const OVER_SLOT: Rect = { x: 650, y: 100, w: 200, h: 150 };
const OFF_SLOT: Rect = { x: 10, y: 10, w: 200, h: 150 };

function candidate(over: Partial<OverlayCandidate> = {}): OverlayCandidate {
  return {
    selector: '[role="menu"]',
    rect: OVER_SLOT,
    insideSlot: false,
    floatingPanelId: null,
    ...over,
  };
}

describe("rectsIntersect", () => {
  it("is true for overlapping rects", () => {
    expect(rectsIntersect(SLOT, OVER_SLOT)).toBe(true);
  });

  it("Overlay outside the slot is ignored", () => {
    expect(rectsIntersect(SLOT, OFF_SLOT)).toBe(false);
  });
});

describe("blockingOverlays", () => {
  it("Overlay outside the slot is ignored", () => {
    expect(blockingOverlays([candidate({ rect: OFF_SLOT })], SLOT)).toHaveLength(0);
  });

  it("Toolbar port menu hides the page", () => {
    const portMenu = candidate({ selector: "[data-nergal-overlay]", insideSlot: false });
    expect(blockingOverlays([portMenu], SLOT)).toHaveLength(1);
  });

  it("ignores an element inside the slot subtree", () => {
    expect(blockingOverlays([candidate({ insideSlot: true })], SLOT)).toHaveLength(0);
  });

  it("Floating panel over the page hides it", () => {
    const other = candidate({ selector: "[data-nergal-overlay]", floatingPanelId: "scratchpad" });
    expect(blockingOverlays([other], SLOT)).toHaveLength(1);
  });

  it("The browser's own floating panel does not hide the page", () => {
    const own = candidate({ selector: "[data-nergal-overlay]", floatingPanelId: BROWSER_FLOATING_PANEL_ID });
    const other = candidate({ selector: "[data-nergal-overlay]", floatingPanelId: "scratchpad" });
    expect(blockingOverlays([own], SLOT)).toHaveLength(0);
    expect(blockingOverlays([own, other], SLOT)).toEqual([other]);
  });

  it("Command palette hides the page", () => {
    expect(OVERLAY_SELECTORS).toContain("[data-nergal-overlay]");
    const palette = candidate({ selector: "[data-nergal-overlay]" });
    expect(blockingOverlays([palette], SLOT)).toHaveLength(1);
  });

  it("covers the dialog, menu and listbox roles", () => {
    expect(OVERLAY_SELECTORS).toEqual(
      expect.arrayContaining(['[role="dialog"]', '[role="menu"]', '[role="listbox"]']),
    );
  });
});

describe("tooltips", () => {
  it("Tab strip tooltip does not hide the page", () => {
    expect(OVERLAY_SELECTORS.some((selector) => selector.includes("tooltip"))).toBe(false);
    expect(OVERLAY_SELECTORS).not.toContain("[role]");
  });
});

describe("surfaces that cover the page", () => {
  it("Fullscreen terminal and quake cover the page", () => {
    expect(workspaceSrc).toContain("data-nergal-overlay={terminalFullscreen");
    expect(quakeSrc).toContain('data-nergal-overlay={phase === "hidden" ? undefined : ""}');
  });

  it("Tab overflow and editors dropdown cover the page", () => {
    expect(tabBarSrc).toContain('<div data-nergal-overlay=""');
    expect(topBarSrc).toContain('<div data-nergal-overlay=""');
  });
});
