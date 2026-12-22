import { describe, expect, it } from "vitest";
import type { CellSnapshot } from "@/lib/types";
import { detectLinks, linkAtCell, splitPathSuffix } from "./linkDetect";

const WIDE = new Set(["✅", "🚀", "中", "文"]);

function cell(ch: string): CellSnapshot {
  return { ch, fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink: null };
}

// Mirrors the backend payload: a wide character is followed by a cell with an empty `ch`.
function rowOf(text: string, cols: number): CellSnapshot[] {
  const cells: CellSnapshot[] = [];
  for (const ch of Array.from(text)) {
    cells.push(cell(ch));
    if (WIDE.has(ch)) cells.push(cell(""));
  }
  while (cells.length < cols) cells.push(cell(" "));
  return cells;
}

const summary = (text: string) => detectLinks(text).map((m) => [m.kind, m.text]);

describe("detectLinks urls", () => {
  it.each([
    ["see https://a.test/x, ok", "https://a.test/x"],
    ["see https://a.test/x. Next", "https://a.test/x"],
    ["see https://a.test/x) end", "https://a.test/x"],
    ["(https://a.test/x)", "https://a.test/x"],
    ["(see https://a.test/a_(b))", "https://a.test/a_(b)"],
  ])("trims %j to %s", (input, url) => {
    expect(summary(input)).toEqual([["url", url]]);
  });

  it("reports a file URI with its own kind", () => {
    expect(summary("file:///a/b")).toEqual([["fileuri", "file:///a/b"]]);
  });

  it("yields one URL and no path candidate for a URL that ends in a file name", () => {
    expect(summary("https://a.test/x/y.ts")).toEqual([["url", "https://a.test/x/y.ts"]]);
  });
});

describe("detectLinks paths", () => {
  it.each([
    ["src/foo.ts", "src/foo.ts"],
    ["./a/b.rs:42", "./a/b.rs:42"],
    ["src/foo.ts:42:7", "src/foo.ts:42:7"],
    ["/abs/path.rs:9", "/abs/path.rs:9"],
    ["main.rs:42", "main.rs:42"],
    ["src/foo.ts.", "src/foo.ts"],
    ["src/foo.ts,", "src/foo.ts"],
    ["(src/foo.ts)", "src/foo.ts"],
    ["'src/foo.ts'", "src/foo.ts"],
    ["Error in src/foo.ts: msg", "src/foo.ts"],
    ["app/[slug]/page.tsx:12", "app/[slug]/page.tsx:12"],
    ["app/(g)/x.tsx:3", "app/(g)/x.tsx:3"],
  ])("finds %j as the path %s", (input, text) => {
    expect(summary(input)).toEqual([["path", text]]);
  });

  it.each(["and", "foo.ts", "~/x", "a/".repeat(2500)])("does not treat %.20s as a candidate", (input) => {
    expect(detectLinks(input)).toEqual([]);
  });
});

describe("splitPathSuffix", () => {
  it.each([
    ["src/foo.ts:42:7", { name: "src/foo.ts", line: 42, col: 7 }],
    ["./a/b.rs:42", { name: "./a/b.rs", line: 42, col: null }],
    ["/abs/path.rs:9", { name: "/abs/path.rs", line: 9, col: null }],
    ["main.rs:42", { name: "main.rs", line: 42, col: null }],
    ["src/foo.ts", { name: "src/foo.ts", line: null, col: null }],
  ])("splits %s", (token, expected) => {
    expect(splitPathSuffix(token)).toEqual(expected);
  });
});

describe("linkAtCell", () => {
  const first = "xx https://a.test/ab";
  const second = "cdefgh";

  it("Wrapped URL joins both rows", () => {
    const grid = [rowOf(first, 20), rowOf(second, 20)];
    const match = linkAtCell(grid, [true, false], 1, 2);
    expect(match).toEqual({
      kind: "url",
      text: "https://a.test/abcdefgh",
      spans: [
        { row: 0, startCol: 3, endCol: 19 },
        { row: 1, startCol: 0, endCol: 5 },
      ],
    });
  });

  it("Unwrapped neighbor rows are not joined", () => {
    const grid = [rowOf(first, 20), rowOf(second, 20)];
    expect(linkAtCell(grid, [false, false], 0, 5)?.text).toBe("https://a.test/ab");
    expect(linkAtCell(grid, [false, false], 1, 2)).toBeNull();
  });

  it.each([
    ["wide cell with an empty continuation", "✅ https://a.test"],
    ["surrogate-pair cell", "🚀 https://a.test"],
  ])("A link after an emoji lines up: starts the span at column 3 after a %s", (_label, text) => {
    const grid = [rowOf(text, 30)];
    const match = linkAtCell(grid, [false], 0, 8);
    expect(match?.spans).toEqual([{ row: 0, startCol: 3, endCol: 16 }]);
    expect(match?.text).toBe("https://a.test");
  });
});

describe("path candidate scenarios", () => {
  const oneRow = (text: string) => [rowOf(text, text.length + 4)];

  it("Bracketed route path", () => {
    const text = "app/[slug]/page.tsx:12";
    const match = linkAtCell(oneRow(text), [false], 0, text.indexOf("page"));
    expect(match?.text).toBe(text);
    expect(match?.spans).toEqual([{ row: 0, startCol: 0, endCol: text.length - 1 }]);
  });

  it("Bare name with a line", () => {
    const text = "main.rs:42";
    const match = linkAtCell(oneRow(text), [false], 0, 2);
    expect(match).toMatchObject({ kind: "path", text });
    expect(match?.spans).toEqual([{ row: 0, startCol: 0, endCol: text.length - 1 }]);
  });

  it("Overlong candidate", () => {
    const text = "a/".repeat(2500);
    expect(text).toHaveLength(5000);
    expect(detectLinks(text)).toEqual([]);
    expect(linkAtCell(oneRow(text), [false], 0, 10)).toBeNull();
  });

  it("Trailing punctuation is not part of the path", () => {
    for (const [text, expected] of [
      ["src/foo.ts:42,", "src/foo.ts:42"],
      ["(src/foo.ts)", "src/foo.ts"],
      ["'src/foo.ts'", "src/foo.ts"],
    ]) {
      const col = text.indexOf("foo");
      const match = linkAtCell(oneRow(text), [false], 0, col);
      expect(match?.text).toBe(expected);
      const start = text.indexOf(expected);
      expect(match?.spans).toEqual([{ row: 0, startCol: start, endCol: start + expected.length - 1 }]);
    }
  });
});
