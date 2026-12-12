import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { logicalLineSelection } from "./lineSelect";

function cell(ch: string): CellSnapshot {
  return { ch, fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink: null };
}

function text(s: string, cols: number): CellSnapshot[] {
  const cells = [...s].map(cell);
  while (cells.length < cols) cells.push(cell(" "));
  return cells;
}

describe("logicalLineSelection trailing blanks", () => {
  it("keeps the real blanks of a wrapped row followed by an empty last row", () => {
    const grid = [text("ab   ", 5), text("", 5)];
    expect(logicalLineSelection([true, false], grid, 0, 5).text).toBe("ab   ");
  });

  it("keeps wrapped-row blanks and trims only the last row", () => {
    const grid = [text("ab c ", 5), text("de   ", 5)];
    expect(logicalLineSelection([true, false], grid, 1, 5).text).toBe("ab c de");
  });
});
