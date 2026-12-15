import { describe, expect, it } from "vitest";
import { visiblePorts } from "./portsList";

describe("visiblePorts", () => {
  it("Child cannot navigate to the app origin", () => {
    expect(visiblePorts([1420, 5173], 1420)).toEqual([5173]);
  });

  it("keeps every port when none is the app port", () => {
    expect(visiblePorts([3000, 5173], 1420)).toEqual([3000, 5173]);
  });
});
