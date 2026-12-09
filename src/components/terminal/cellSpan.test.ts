import { describe, expect, it } from "vitest";
import { cellSpan, ownerCol } from "./cellSpan";

const row = (...chars: string[]) => chars.map((ch) => ({ ch }));

describe("cellSpan", () => {
  it.each([
    ["an emoji followed by its continuation", row("✅", "", " "), 0, 2],
    ["a CJK character followed by its continuation", row("中", "", "文", ""), 2, 2],
    ["a narrow letter", row("a", "b"), 0, 1],
    ["a width-1 emoji with no continuation", row("☀", " "), 0, 1],
  ])("is the width of %s", (_label, cells, x, expected) => {
    expect(cellSpan(cells, x)).toBe(expected);
  });
});

describe("ownerCol", () => {
  const cells = row("中", "", "a");

  it("maps a continuation column to the previous column", () => {
    expect(ownerCol(cells, 1)).toBe(0);
  });

  it("leaves any other column alone", () => {
    expect(ownerCol(cells, 0)).toBe(0);
    expect(ownerCol(cells, 2)).toBe(2);
  });
});
