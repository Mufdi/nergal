import { describe, expect, it } from "vitest";
import { isDescriptionTooComplex, previewRefusal } from "@/lib/markdown/previewGuard";

const filled = (unit: string, size: number) => unit.repeat(Math.ceil(size / unit.length)).slice(0, size);
const wideTable = (columns: number, rows: number) =>
  `|${"a|".repeat(columns)}\n|${"-|".repeat(columns)}\n${"a\n".repeat(rows)}`;
const table = (rows: number) => {
  const row = "| `some_value` | **text** with a [link](https://a.b/c) | plain words | 12 |\n";
  return `| A | B | C | D |\n| --- | --- | --- | --- |\n${row.repeat(rows)}`;
};
const SECTION =
  "## Section\n\nSome **bold** text with a [link](https://example.com) and `code`, over more than one line as a README has.\n\n" +
  "- item one of the list\n- item two with `code`\n  - a nested one\n\n```sh\nnpm install something [x]\n```\n\n> a quote\n\n" +
  "| a | b |\n|---|---|\n| one | two |\n\n";

describe("A text that would block the window is refused before it is parsed", () => {
  it.each([
    ["a wide table with short rows", wideTable(2_000, 1_000)],
    ["a wide table in a quote", wideTable(1_000, 1_000).replace(/^/gm, "> ")],
    ["emphasis marks", filled("a**b*", 32_000)],
    ["emphasis marks after a line with a no-break space", filled("a**b*\n\u00a0\n", 64_000)],
    ["nested emphasis", "*a ".repeat(8_000) + " a*".repeat(8_000)],
    ["closing brackets", filled("]", 32_000)],
    ["words after an open image", `![${filled("a ", 60_000)}`],
    ["comments without an end", `a ${filled("<!-- b ", 60_000)}`],
    ["escaped backticks", `a ${filled("\\```b ", 60_000)}`],
    ["plain lines after a quote", `> a\n${filled("b\n", 40_000)}`],
    ["a fence that is HTML", `<div>\n\`\`\`\n\n${filled("a**b*", 60_000)}`],
    ["a table after HTML inside a list", `- a\n\n  <div>\n${wideTable(1_000, 1_000)}`],
    ["a table after HTML inside a numbered list", `1. a\n\n   <p>\n${wideTable(1_000, 1_000)}`],
    ["emphasis marks after HTML inside a list", `- a\n\n  <div>\n${filled("a**b*", 60_000)}`],
    ["emphasis marks after HTML inside a numbered list", `1. a\n\n   <p>\n${filled("a**b*", 60_000)}`],
    ["a fence after a hidden one", `\uFEFF\`\`\`\nx\n\`\`\`\n\n${filled("a**b*", 60_000)}`],
  ])("%s", (_name, text) => {
    expect(isDescriptionTooComplex(text)).toBe(true);
    expect(previewRefusal(text)).toBe("This file would take too long to preview.");
  });

  it.each([
    ["quotes", ">".repeat(65_536)],
    ["lists", "- ".repeat(30_000)],
    ["footnotes", "[^1]: ".repeat(2_000)],
  ])("Deep nesting of %s", (_name, text) => {
    expect(isDescriptionTooComplex(text)).toBe(true);
    expect(previewRefusal(text)).toBe("This file could not be previewed.");
  });

  it("measures a long row of spaces at once", () => {
    const start = performance.now();

    isDescriptionTooComplex(`a\n- |${" ".repeat(60_000)}x`);

    expect(performance.now() - start).toBeLessThan(1_000);
  });
});

describe("Ordinary texts still show", () => {
  it.each([
    ["a README of 64 KiB", filled(SECTION, 65_536)],
    ["a README of 256 KiB", filled(SECTION, 262_144)],
    ["a table of 300 rows", table(300)],
    ["a fenced log", `# Log\n\n\`\`\`\n${"2026-01-01 10:00:00 INFO [worker] job 12\n".repeat(3_000)}\`\`\`\n`],
  ])("in the file preview: %s", (_name, text) => {
    expect(previewRefusal(text)).toBeNull();
  });

  it.each([
    ["a README of 32 KiB", filled(SECTION, 32_768)],
    ["a table of 300 rows", table(300)],
    ["300 commits in one list", "* [`0123456`](https://a.b/c/0123456) fix(core): a **fix** for snake_case_name by @someone in #12\n".repeat(300)],
    ["the HTML list of a dependency bot", `<details>\n<summary>Commits</summary>\n<ul>\n${'<li><a href="https://a.b/c"><code>0123456</code></a> Fix [x] in #12</li>\n'.repeat(400)}</ul>\n</details>\n`],
    ["a fenced log", `Fails:\n\n\`\`\`\n${"2026-01-01 10:00:00 INFO [worker] job 12\n".repeat(1_000)}\`\`\`\n`],
  ])("in a description: %s", (_name, text) => {
    expect(isDescriptionTooComplex(text)).toBe(false);
  });
});
