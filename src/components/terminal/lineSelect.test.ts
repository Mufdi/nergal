import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { logicalLineSelection, tripleClickSelection } from "./lineSelect";

function cell(ch: string): CellSnapshot {
  return {
    ch,
    fg: null,
    bg: null,
    bold: false,
    italic: false,
    underline: false,
    reverse: false,
    hyperlink: null,
  };
}

function row(chars: string[], cols: number): CellSnapshot[] {
  const cells = chars.map(cell);
  while (cells.length < cols) cells.push(cell(" "));
  return cells;
}

const text = (s: string, cols: number) => row([...s], cols);

describe("logicalLineSelection", () => {
  it("One row line", () => {
    const grid = [text("abc", 10), text("def", 10)];
    expect(logicalLineSelection([false, false], grid, 1, 10)).toEqual({
      first: 1,
      last: 1,
      text: "def",
    });
  });

  it("Wrapped line is one selection", () => {
    const grid = [text("zz", 10), text("0123456789", 10), text("abc", 10)];
    const wrapped = [false, true, false];
    const expected = { first: 1, last: 2, text: "0123456789abc" };
    expect(logicalLineSelection(wrapped, grid, 1, 10)).toEqual(expected);
    expect(logicalLineSelection(wrapped, grid, 2, 10)).toEqual(expected);
  });

  it("follows a chain of three rows", () => {
    const grid = [text("aaaa", 4), text("bbbb", 4), text("cc", 4)];
    expect(logicalLineSelection([true, true, false], grid, 0, 4)).toEqual({
      first: 0,
      last: 2,
      text: "aaaabbbbcc",
    });
  });

  it("does not overrun the first or last grid row", () => {
    const grid = [text("aaaa", 4), text("bb", 4)];
    expect(logicalLineSelection([false, true], grid, 1, 4)).toMatchObject({ first: 1, last: 1 });
    expect(logicalLineSelection([true, false], grid, 0, 4)).toMatchObject({ first: 0, last: 1 });
  });

  it("gives empty text for a blank row", () => {
    expect(logicalLineSelection([false], [text("", 6)], 0, 6).text).toBe("");
  });

  it("Double-width characters copy once", () => {
    const emoji = row(["✅", "", " ", "a", "b"], 8);
    const cjk = row(["中", "", "文", ""], 8);
    expect(logicalLineSelection([false], [emoji], 0, 8).text).toBe("✅ ab");
    expect(logicalLineSelection([false], [cjk], 0, 8).text).toBe("中文");
  });
});

describe("triple click", () => {
  it("Triple click selects a line", () => {
    const grid = [text("hello world", 20)];

    const selection = tripleClickSelection(grid, [false], 0, 20, 0);

    expect(selection.text).toBe("hello world");
  });
});

describe("tripleClickSelection", () => {
  it("anchors on the first row of the chain even when the last row was clicked", () => {
    const grid = [text("zz", 10), text("0123456789", 10), text("abc", 10)];
    const selection = tripleClickSelection(grid, [false, true, false], 2, 10, 7);

    expect(selection).toEqual({
      anchor: { row: 1, col: 0 },
      head: { row: 2, col: 9 },
      anchorRow: 1,
      scrollOffset: 7,
      text: "0123456789abc",
    });
  });
});
