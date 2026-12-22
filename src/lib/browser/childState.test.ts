import { describe, expect, it } from "vitest";
import { computeChildState, pickSlotRect, type ChildStateInput, type Rect } from "./childState";

const SLOT: Rect = { x: 600, y: 80, w: 500, h: 700 };
const OVERLAY_ON_SLOT: Rect = { x: 650, y: 100, w: 200, h: 150 };
const OVERLAY_OFF_SLOT: Rect = { x: 10, y: 10, w: 200, h: 150 };

function input(over: Partial<ChildStateInput> = {}): ChildStateInput {
  return {
    panelShown: true,
    isActiveTab: true,
    isActiveSession: true,
    slot: SLOT,
    overlayRects: [],
    appWindow: { w: 1600, h: 900 },
    ...over,
  };
}

describe("computeChildState", () => {
  it("is visible with the slot rect when nothing hides it", () => {
    expect(computeChildState(input())).toEqual({ visible: true, rect: SLOT });
  });

  it("Inactive tabs are hidden", () => {
    expect(computeChildState(input({ isActiveTab: false })).visible).toBe(false);
  });

  it("Browser not shown hides every child", () => {
    expect(computeChildState(input({ panelShown: false })).visible).toBe(false);
    expect(computeChildState(input({ isActiveSession: false })).visible).toBe(false);
  });

  it("hides a child whose slot has no width", () => {
    expect(computeChildState(input({ slot: { ...SLOT, w: 0 } })).visible).toBe(false);
  });

  it("hides a child with no slot rect", () => {
    expect(computeChildState(input({ slot: null })).visible).toBe(false);
  });

  it("ignores an overlay that does not touch the slot", () => {
    expect(computeChildState(input({ overlayRects: [OVERLAY_OFF_SLOT] })).visible).toBe(true);
  });

  it("hides the child while an overlay intersects the slot", () => {
    expect(computeChildState(input({ overlayRects: [OVERLAY_ON_SLOT] })).visible).toBe(false);
  });

  it("Nested overlays keep it hidden", () => {
    const inner: Rect = { x: 700, y: 120, w: 100, h: 100 };
    expect(computeChildState(input({ overlayRects: [OVERLAY_ON_SLOT, inner] })).visible).toBe(false);
    expect(computeChildState(input({ overlayRects: [inner] })).visible).toBe(false);
    expect(computeChildState(input({ overlayRects: [] })).visible).toBe(true);
  });
});

describe("session switches", () => {
  it("Pages keep state across session switches", () => {
    const away = computeChildState(input({ isActiveSession: false }));
    const back = computeChildState(input());

    expect(away.visible).toBe(false);
    expect(back).toEqual({ visible: true, rect: SLOT });
  });
});

function fakeEl(attrs: string[], rect: { x: number; y: number; width: number; height: number }) {
  return {
    hasAttribute: (name: string) => attrs.includes(name),
    getBoundingClientRect: () => rect,
  };
}

describe("pickSlotRect", () => {
  it("returns the rect of the slot element and not its dock container", () => {
    const container = fakeEl([], { x: 560, y: 40, width: 600, height: 800 });
    const slot = fakeEl(["data-browser-webview-slot"], { x: 600, y: 80, width: 500, height: 700 });
    expect(pickSlotRect([container, slot])).toEqual(SLOT);
    expect(pickSlotRect([slot, container])).toEqual(SLOT);
  });

  it("returns null when no element carries the slot marker", () => {
    const container = fakeEl([], { x: 560, y: 40, width: 600, height: 800 });
    expect(pickSlotRect([container])).toBeNull();
  });
});
