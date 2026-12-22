import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { wordRangeIn } from "./wordRange";

function row(chars: string[]): CellSnapshot[] {
  return chars.map((ch) => ({
    ch,
    fg: null,
    bg: null,
    bold: false,
    italic: false,
    underline: false,
    reverse: false,
    hyperlink: null,
  }));
}

describe("wordRangeIn", () => {
  it("keeps a wide character and its continuation cell inside the word", () => {
    const cells = row(["a", "中", "", "文", "", " ", "b"]);
    expect(wordRangeIn(cells, cells.length, 2)).toEqual({ startCol: 0, endCol: 4 });
    expect(wordRangeIn(cells, cells.length, 3)).toEqual({ startCol: 0, endCol: 4 });
  });

  it("does not select a word from an empty cell that follows a space", () => {
    const cells = row(["a", " ", "", "b"]);
    expect(wordRangeIn(cells, cells.length, 2)).toBeNull();
  });

  it("does not run past a space into the next word", () => {
    const cells = row(["a", "b", " ", "", "", "c"]);
    expect(wordRangeIn(cells, cells.length, 0)).toEqual({ startCol: 0, endCol: 1 });
  });

  it("returns null on a space or an empty cell at column 0", () => {
    const cells = row(["", " ", "a"]);
    expect(wordRangeIn(cells, cells.length, 0)).toBeNull();
    expect(wordRangeIn(cells, cells.length, 1)).toBeNull();
  });
});

describe("double click", () => {
  it("Double click still selects a word", () => {
    const cells = row([..."cargo test --all"]);
    expect(wordRangeIn(cells, cells.length, 6)).toEqual({ startCol: 6, endCol: 9 });
  });
});
