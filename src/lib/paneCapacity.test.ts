import { describe, expect, it } from "vitest";
import { PANE_HANDLE_PX, maxPaneCount, paneCapacity } from "./paneLayout";

const MIN = 500;

describe("paneCapacity", () => {
  it("equals maxPaneCount when the right panel is closed", () => {
    for (const row of [400, 1200, 1516, 2046, 3000]) {
      expect(paneCapacity(row, 0, MIN)).toBe(maxPaneCount(row, MIN));
    }
  });

  it("counts the open right panel and its handle as pane room", () => {
    const row = 1200;
    const panel = 600;
    expect(paneCapacity(row, panel, MIN)).toBe(maxPaneCount(row + panel + PANE_HANDLE_PX, MIN));
    expect(paneCapacity(row, panel, MIN)).toBe(3);
  });

  it("gives the same capacity with the panel open or closed for the same window", () => {
    const total = 2046;
    const panel = 830;
    const openRow = total - panel - PANE_HANDLE_PX;
    expect(maxPaneCount(openRow, MIN)).toBe(2);
    expect(paneCapacity(openRow, panel, MIN)).toBe(4);
    expect(paneCapacity(total, 0, MIN)).toBe(4);
  });

  it("never drops below one pane", () => {
    expect(paneCapacity(100, 0, MIN)).toBe(1);
    expect(paneCapacity(100, 50, MIN)).toBe(1);
  });

  it("a wider right panel never lowers capacity", () => {
    expect(paneCapacity(1200, 900, MIN)).toBeGreaterThanOrEqual(paneCapacity(1200, 300, MIN));
  });
});
