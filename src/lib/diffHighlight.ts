import { css } from "@codemirror/lang-css";
import { html } from "@codemirror/lang-html";
import { javascript } from "@codemirror/lang-javascript";
import { json } from "@codemirror/lang-json";
import { markdown } from "@codemirror/lang-markdown";
import { rust } from "@codemirror/lang-rust";
import type { Language } from "@codemirror/language";
import { highlightTree, tagHighlighter, tags } from "@lezer/highlight";
import type { DiffLine, Hunk } from "@/lib/prDiff";
import { computeMarks, needsMarks } from "@/lib/wordDiff";

export interface SyntaxSpan {
  from: number;
  to: number;
  token: string;
}

interface Grammar {
  language: () => Language;
  /// Openings that a chunk can start inside of.
  prefixes: string[];
  blockComments: boolean;
}

const SEGMENT_LINES = 2000;
const MAX_LINE = 2000;
const SLICE_MS = 8;

const script = (typescript: boolean, jsx: boolean): Grammar => ({
  language: () => javascript({ typescript, jsx }).language,
  prefixes: ["function _(){", "class _{", "const _={"],
  blockComments: true,
});
const plain = (language: () => Language): Grammar => ({ language, prefixes: [], blockComments: false });
const styles: Grammar = { language: () => css().language, prefixes: ["a{"], blockComments: true };

const TS = script(true, false);
const JS = script(false, false);
const MARKDOWN = plain(() => markdown().language);
const HTML = plain(() => html().language);

const GRAMMARS: Record<string, Grammar> = {
  ts: TS,
  mts: TS,
  cts: TS,
  tsx: script(true, true),
  js: JS,
  mjs: JS,
  cjs: JS,
  jsx: script(false, true),
  json: plain(() => json().language),
  md: MARKDOWN,
  markdown: MARKDOWN,
  mdx: MARKDOWN,
  css: styles,
  scss: styles,
  html: HTML,
  htm: HTML,
  rs: { language: () => rust().language, prefixes: ["fn _(){", "impl _{", "struct _{"], blockComments: true },
};

const highlighter = tagHighlighter([
  { tag: [tags.keyword, tags.self], class: "keyword" },
  { tag: [tags.string, tags.special(tags.string), tags.regexp, tags.attributeValue, tags.url], class: "string" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom, tags.unit, tags.color], class: "number" },
  { tag: tags.comment, class: "comment" },
  { tag: [tags.typeName, tags.className, tags.namespace], class: "type" },
  {
    tag: [
      tags.function(tags.variableName),
      tags.function(tags.propertyName),
      tags.function(tags.definition(tags.variableName)),
      tags.macroName,
    ],
    class: "function",
  },
  { tag: [tags.propertyName, tags.attributeName], class: "property" },
  { tag: [tags.tagName, tags.heading], class: "tag" },
  { tag: tags.operator, class: "operator" },
  { tag: [tags.meta, tags.processingInstruction], class: "meta" },
]);

interface Sides {
  old: DiffLine[];
  new: DiffLine[];
  places: Map<DiffLine, { side: "old" | "new"; segment: number }>;
}

type JobKey = string | DiffLine;

interface Job {
  key: JobKey;
  jobs: Map<JobKey, Job>;
  users: number;
  steps: Generator<void, void>;
}

const NO_SPANS: SyntaxSpan[] = [];
const coloured = new WeakMap<DiffLine, SyntaxSpan[]>();
const sidesOf = new WeakMap<Hunk, Sides>();
const jobsOf = new WeakMap<Hunk, Map<JobKey, Job>>();
const listeners = new Set<() => void>();
const queue: Job[] = [];
let scheduled = false;

export function subscribeDecorations(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function coloursOf(line: DiffLine): SyntaxSpan[] {
  return coloured.get(line) ?? NO_SPANS;
}

export function carryColours(from: DiffLine, to: DiffLine): void {
  const spans = coloured.get(from);
  if (spans) coloured.set(to, spans);
}

function splitSides(chunk: Hunk): Sides {
  let sides = sidesOf.get(chunk);
  if (sides) return sides;
  sides = { old: [], new: [], places: new Map() };
  for (const line of chunk.body) {
    const side = line.type === "remove" ? "old" : "new";
    sides.places.set(line, { side, segment: Math.floor(sides[side].length / SEGMENT_LINES) });
    sides[side].push(line);
    if (line.type === "context") sides.old.push(line);
  }
  sidesOf.set(chunk, sides);
  return sides;
}

function* parse(language: Language, text: string) {
  const parsing = language.parser.startParse(text);
  for (;;) {
    const tree = parsing.advance();
    if (tree) return tree;
    yield;
  }
}

function* bestParse(grammar: Grammar, text: string) {
  const language = grammar.language();
  const open = text.indexOf("/*");
  const close = text.indexOf("*/");
  const prefixes = [...grammar.prefixes];
  if (grammar.blockComments && close >= 0 && (open < 0 || close < open)) prefixes.push("/*");

  let best = null;
  for (const prefix of ["", ...prefixes]) {
    const tree = yield* parse(language, prefix + text);
    let errors = 0;
    tree.iterate({ enter: (node) => void (node.type.isError && errors++) });
    if (!best || errors < best.errors) best = { tree, errors, offset: prefix.length };
    if (errors === 0) break;
    yield;
  }
  return best!;
}

function* colourSegment(grammar: Grammar, lines: DiffLine[], side: "old" | "new") {
  const texts = lines.map((line) => (line.content.length > MAX_LINE ? "" : line.content));
  const { tree, offset } = yield* bestParse(grammar, texts.join("\n"));
  yield;

  const spans: SyntaxSpan[][] = texts.map(() => []);
  let row = 0;
  let rowStart = 0;
  highlightTree(
    tree,
    highlighter,
    (from, to, token) => {
      const start = Math.max(from - offset, 0);
      const end = to - offset;
      while (row < texts.length && start > rowStart + texts[row].length) rowStart += texts[row++].length + 1;
      for (let i = row, at = rowStart; i < texts.length && at < end; at += texts[i++].length + 1) {
        const piece = { from: Math.max(start - at, 0), to: Math.min(end - at, texts[i].length), token };
        if (piece.to > piece.from) spans[i].push(piece);
      }
    },
    offset,
  );

  lines.forEach((line, i) => {
    // A context line is on both sides; the new side decides its colours.
    if (side === "old" && line.type === "context") return;
    coloured.set(line, spans[i].length > 0 ? spans[i] : NO_SPANS);
  });
}

function schedule() {
  if (scheduled || queue.length === 0) return;
  scheduled = true;
  // A timer set from a frame callback runs after that frame is painted.
  requestAnimationFrame(() => setTimeout(runSlice));
}

function runSlice() {
  scheduled = false;
  const deadline = performance.now() + SLICE_MS;
  let finished = false;
  while (queue.length > 0 && performance.now() < deadline) {
    const job = queue[0];
    if (job.users > 0) {
      try {
        if (!job.steps.next().done) continue;
        finished = true;
      } catch (error) {
        console.error("[diff] highlight failed:", error);
        // Left in `jobs`, so that the rows that mount later do not parse it again.
        queue.shift();
        continue;
      }
    }
    queue.shift();
    job.jobs.delete(job.key);
  }
  if (finished) listeners.forEach((listener) => listener());
  schedule();
}

function take(chunk: Hunk, key: JobKey, first: boolean, steps: () => Generator<void, void>): () => void {
  let jobs = jobsOf.get(chunk);
  if (!jobs) jobsOf.set(chunk, (jobs = new Map()));
  let job = jobs.get(key);
  if (!job) {
    job = { key, jobs, users: 0, steps: steps() };
    jobs.set(key, job);
    if (first) queue.unshift(job);
    else queue.push(job);
    schedule();
  }
  job.users++;
  const taken = job;
  // Dropped by the queue and not here: one commit releases the old rows before the new ones ask,
  // and a parse they share must not start over.
  return () => void taken.users--;
}

function requestColours(chunk: Hunk, line: DiffLine): (() => void) | undefined {
  const grammar = GRAMMARS[chunk.ownFile.slice(chunk.ownFile.lastIndexOf(".") + 1).toLowerCase()];
  if (!grammar || coloured.has(line)) return;
  const sides = splitSides(chunk);
  const place = sides.places.get(line);
  if (!place) return;
  return take(chunk, `${place.side}:${place.segment}`, false, () => {
    const start = place.segment * SEGMENT_LINES;
    return colourSegment(grammar, sides[place.side].slice(start, start + SEGMENT_LINES), place.side);
  });
}

function requestMarks(chunk: Hunk, line: DiffLine): (() => void) | undefined {
  if (!needsMarks(chunk, line)) return;
  // Ahead of the colours: a pair costs far less than a parse.
  return take(chunk, line, true, function* () {
    computeMarks(chunk, line);
  });
}

/// Asks for the word marks and colours of a mounted line, both made after the rows are painted.
/// The returned call gives the request up; work that nobody asks for any more is dropped.
export function requestDecorations(chunk: Hunk, line: DiffLine): () => void {
  const releases = [requestMarks(chunk, line), requestColours(chunk, line)];
  return () => releases.forEach((release) => release?.());
}
