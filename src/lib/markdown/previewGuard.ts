export const PREVIEW_LIMIT = 262_144;
// micromark's autolink pass is quadratic in the length of a paragraph, so size alone does not bound
// the render: one pasted log with an open `[` took 36 s at 256 KB. At this budget (one run of 50,000
// characters) the worst log and URL shapes render in 0.9 to 1.9 s with production React in node.
export const PREVIEW_COST_BUDGET = 2_500_000_000;
/// Estimated milliseconds. A file is the user's own choice to open; anyone can write a description.
export const FILE_RENDER_BUDGET = 4_000;
export const DESCRIPTION_RENDER_BUDGET = 300;
/// Each level of quote or list is a level of recursion, and the stack overflows near 4,000.
const NESTING_LIMIT = 100;

const FENCE = /^ {0,3}(`{3,}|~{3,})(.*)$/;

/// The sum of the squared lengths of the runs of lines without a blank line, fenced code left out.
/// A run counts from its first `[`: without one the autolink pass stays linear.
function renderCost(text: string): number {
  let cost = 0;
  let run = 0;
  let fence: string | null = null;
  const close = () => {
    cost += run * run;
    run = 0;
  };
  for (const line of text.split("\n")) {
    const marker = FENCE.exec(line.trimEnd());
    if (fence) {
      if (marker && marker[1].startsWith(fence) && marker[2] === "") fence = null;
    } else if (marker && !(marker[1].startsWith("`") && marker[2].includes("`"))) {
      close();
      fence = marker[1];
    } else if (line.trim() === "") {
      close();
    } else if (run > 0) {
      run += line.length + 1;
    } else if (line.includes("[")) {
      run = line.length - line.indexOf("[") + 1;
    }
  }
  close();
  return cost;
}

// Milliseconds in node with production React, measured per shape at 4 to 64 KiB. The squared ones
// are where micromark or mdast walks everything before a mark again for each new mark.
const MS = {
  line: 0.012,
  block: 0.08,
  inline: 0.02,
  open: 0.004,
  tag: 0.07,
  row: 0.05,
  cell: 0.0065,
  level: 0.02,
  emphasis2: 8.5e-5,
  bracket2: 1.5e-5,
  /// Per word that could start an address after a `[`, and piece of its paragraph.
  word: 4e-5,
  lazy2: 1.3e-4,
  /// Per line of a paragraph that could end it as a table, a heading or a rule.
  rule2: 2e-5,
  container2: 3.5e-4,
  footnote2: 3.4e-4,
  /// Per mark without a partner and character of its paragraph, which is walked again for each one.
  scan: 2e-4,
  strayBracket: 1e-4,
};

// The quote, list and footnote marks that open a line, tabs and spaces included. All of them nest.
const CONTAINERS = /^(?:[ \t]*(?:>|\[\^[^\][\s]+\]:|(?:[-+*]|\d{1,9}[.)])(?=[ \t]|$)))+/;
const LIST_MARK = /[-+*]|\d+[.)]|\]:/g;
const TOP_BULLET = /^ {0,3}[-+*][ \t]+\S/;
// Not one pattern for the whole row: that backtracks for minutes on a long row of spaces.
const isTableRule = (line: string) => line.includes("-") && !/[^ \t|:-]/.test(line);
// These HTML blocks show as one plain text up to the next blank line, so their marks cost nothing.
const HTML_BLOCK =
  /^ {0,3}<\/?(?:blockquote|br|center|dd|details|div|dl|dt|h[1-6]|hr|li|ol|p|summary|table|tbody|td|th|thead|tr|ul)(?:[ \t>]|\/>|$)/i;
// HTML that runs on past a blank line, up to its own end mark.
const HTML_LONG = /<(?:[!?]|script|pre|style|textarea)/i;
const ENDS_TABLE = /^(?: {4}| {0,3}(?:[>#<`~*+\t-]|\d))/;
const UNDERLINE = /^[ \t]*(?:=+|-+)[ \t]*$/;

const NEW_PARAGRAPH = { emphasis: 0, brackets: 0, words: 0, marks: 0, scans: 0, strays: 0, opened: 0, length: 0 };

const count = (text: string, pattern: RegExp) => text.match(pattern)?.length ?? 0;

const cellsOf = (row: string) => row.trim().replace(/^\||\\\||\|$/g, "").split("|");

/// Whether two lines that open a run are the head of a table for sure.
function opensTable(head: string, rule: string): boolean {
  if (ENDS_TABLE.test(head) || /^ {0,3}\[/.test(head) || rule.startsWith("    ")) return false;
  const cells = cellsOf(rule);
  return cells.length > 1 && cells.length === cellsOf(head).length && cells.every((c) => /^:?-+:?$/.test(c.trim()));
}

/// Marks of `*`, `_` and `~` that can open or close an emphasis, in pairs.
function emphasisMarks(line: string): number {
  let marks = 0;
  for (const { 0: run, index } of line.matchAll(/\*+|_+|~+/g)) {
    const before = line[index - 1] ?? " ";
    const after = line[index + run.length] ?? " ";
    if (/\s/.test(before) && /\s/.test(after)) continue;
    if (run[0] === "_" && /\w/.test(before) && /\w/.test(after)) continue;
    marks += Math.ceil(run.length / 2);
  }
  return marks;
}

/// Estimated milliseconds to render `text`, or null when it nests too deep to render at all.
function renderTime(text: string): number | null {
  let time = 0;
  let containers = 0;
  let footnotes = 0;
  let fence: string | null = null;
  // Cleared where a fence can be plain text or end early. Text taken for fenced would go unmeasured.
  let trustFences = true;
  let run = { ...NEW_PARAGRAPH, lazy: 0, rules: 0, columns: 0, open: false, contained: false, html: false, raw: false, table: false };
  const closeParagraph = () => {
    time += MS.emphasis2 * run.emphasis ** 2 + MS.bracket2 * run.brackets ** 2 + MS.word * run.words * (run.words + run.marks);
    time += (MS.scan * run.scans + MS.strayBracket * run.strays) * run.length;
    run = { ...run, ...NEW_PARAGRAPH };
  };
  const closeRun = () => {
    closeParagraph();
    time += MS.lazy2 * run.lazy ** 2 + MS.rule2 * run.rules ** 2;
    run = { ...run, lazy: 0, rules: 0, columns: 0, open: false, contained: false, html: false, raw: false, table: false };
  };
  let listIndent = 0;
  let quoted = false;
  let head: string | null = null;

  for (const line of text.replace(/^\uFEFF/, "").split(/\r\n|\r|\n/)) {
    time += MS.line;
    const marker = FENCE.exec(line);
    if (fence) {
      if (marker && marker[1].startsWith(fence) && !/[^ \t]/.test(marker[2])) fence = null;
      continue;
    }
    if (marker && !(marker[1].startsWith("`") && marker[2].includes("`"))) {
      if (line[0] === " " || run.html) trustFences = false;
      if (trustFences) {
        closeRun();
        fence = marker[1];
        continue;
      }
    }
    const prefix = CONTAINERS.exec(line)?.[0] ?? "";
    const rest = line.slice(prefix.length);
    if (prefix !== "") {
      footnotes += count(prefix, /\]:/g);
      const quotes = count(prefix, />/g);
      const lists = count(prefix, LIST_MARK);
      if (quotes + lists > NESTING_LIMIT) return null;
      time += MS.level * quotes + MS.block * lists;
      const indent = prefix.length - prefix.trimStart().length;
      time += MS.level * (indent / 2);
      if (quotes > 0 && (!quoted || lists > 0)) containers++;
      if (lists > 0) {
        containers += lists - 1 + (indent > listIndent ? 1 : 0);
        listIndent = indent;
      }
    }
    quoted = prefix.includes(">");
    // Not `trim`: a line with only a no-break space does not end a paragraph.
    if (!/[^ \t]/.test(rest) && !quoted) {
      closeRun();
      if (prefix === "") continue;
    }
    if (run.open && UNDERLINE.test(rest)) containers++;
    if (!run.open) {
      run.open = true;
      // Indented, it can sit in a list item, which the next line ends together with the HTML.
      run.raw = line[0] === "<" && HTML_BLOCK.test(line);
      time += MS.block;
      head = prefix === "" ? line : null;
    } else {
      run.table ||= head !== null && prefix === "" && opensTable(head, line);
      head = null;
    }
    if (rest.includes("<")) {
      run.html ||= /^[ \t]*</.test(rest);
      if (HTML_LONG.test(rest)) trustFences = false;
    }
    if (run.raw) continue;
    if (run.table) {
      if (ENDS_TABLE.test(line)) run.table = false;
      closeParagraph();
    }
    if (prefix !== "") run.contained = true;
    else if (run.contained) run.lazy++;
    if (TOP_BULLET.test(line)) closeParagraph();
    if (isTableRule(rest)) run.columns = Math.max(run.columns, count(rest, /-+/g));
    if (run.columns > 0) time += MS.row + MS.cell * run.columns;

    run.emphasis += emphasisMarks(rest);
    for (const [bracket] of rest.matchAll(/\\?[[\]]/g)) {
      time += MS.open;
      if (bracket === "[") run.opened++;
      else if (bracket !== "\\[") {
        run.brackets++;
        if (run.opened > 0) run.opened--;
        else run.strays++;
      }
    }
    if (run.words > 0 || rest.includes("[")) run.words += count(rest, /[A-Za-z0-9_+.-]+/g) + 1;
    run.scans += count(rest, /<[!?]|\\`|`{4,}/g);
    run.length += line.length + 1;
    if (/^[ \t]*[-=|:<`~#]/.test(rest)) {
      time += MS.block;
      if (!run.table) run.rules++;
    }
    const tags = count(rest, /<|:\/\/|www\./g);
    const marks = count(rest, /[|`\]&\\@*_~]| {2}$/g);
    time += MS.tag * tags + MS.inline * marks;
    run.marks += tags + marks;
  }
  closeRun();
  return time + MS.container2 * containers ** 2 + MS.footnote2 * footnotes ** 2;
}

export function previewRefusal(text: string): string | null {
  if (text.length > PREVIEW_LIMIT) return "This file is too large to preview (over 256 KB).";
  if (renderCost(text) > PREVIEW_COST_BUDGET) return "This file would take too long to preview.";
  const time = renderTime(text);
  if (time === null) return "This file could not be previewed.";
  return time > FILE_RENDER_BUDGET ? "This file would take too long to preview." : null;
}

export function isDescriptionTooComplex(text: string): boolean {
  if (renderCost(text) > PREVIEW_COST_BUDGET) return true;
  const time = renderTime(text);
  return time === null || time > DESCRIPTION_RENDER_BUDGET;
}
