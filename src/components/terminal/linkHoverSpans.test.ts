import { describe, expect, it } from "vitest";
import { spansEqual } from "./linkHover";

const a = { row: 1, startCol: 2, endCol: 5 };

describe("spansEqual", () => {
  it("treats null and an empty list as the same absence of hover", () => {
    expect(spansEqual(null, undefined)).toBe(true);
    expect(spansEqual(null, [])).toBe(true);
  });

  it("is true for equal spans and false for a moved or added one", () => {
    expect(spansEqual([a], [{ ...a }])).toBe(true);
    expect(spansEqual([a], [{ ...a, endCol: 6 }])).toBe(false);
    expect(spansEqual([a], [a, { row: 2, startCol: 0, endCol: 1 }])).toBe(false);
    expect(spansEqual(null, [a])).toBe(false);
  });
});
