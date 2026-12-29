import { pairLines } from "@/lib/diffModel";
import type { DiffLine, Hunk } from "@/lib/prDiff";

export interface TextSpan {
  from: number;
  to: number;
}

export interface WordDiff {
  old: TextSpan[];
  new: TextSpan[];
}

const MAX_LINE = 500;
const MAX_CELLS = 40_000;
const MIN_COMMON = 0.4;
const WORD = /[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu;

const visibleLength = (text: string) => text.replace(/\s/g, "").length;

function commonTokens(before: string[], after: string[]): [boolean[], boolean[]] | null {
  const kept: [boolean[], boolean[]] = [before.map(() => false), after.map(() => false)];
  let start = 0;
  const shortest = Math.min(before.length, after.length);
  while (start < shortest && before[start] === after[start]) start++;
  let end = 0;
  while (end < shortest - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  for (let i = 0; i < start; i++) kept[0][i] = kept[1][i] = true;
  for (let i = 1; i <= end; i++) kept[0][before.length - i] = kept[1][after.length - i] = true;

  const rows = before.length - start - end;
  const columns = after.length - start - end;
  if (rows * columns > MAX_CELLS) return null;
  const width = columns + 1;
  const length = new Uint16Array((rows + 1) * width);
  for (let i = rows - 1; i >= 0; i--) {
    for (let j = columns - 1; j >= 0; j--) {
      length[i * width + j] =
        before[start + i] === after[start + j]
          ? length[(i + 1) * width + j + 1] + 1
          : Math.max(length[(i + 1) * width + j], length[i * width + j + 1]);
    }
  }
  for (let i = 0, j = 0; i < rows && j < columns; ) {
    if (before[start + i] === after[start + j]) {
      kept[0][start + i++] = true;
      kept[1][start + j++] = true;
    } else if (length[(i + 1) * width + j] >= length[i * width + j + 1]) i++;
    else j++;
  }
  return kept;
}

function changedSpans(tokens: string[], kept: boolean[]): TextSpan[] {
  const spans: TextSpan[] = [];
  let at = 0;
  tokens.forEach((token, i) => {
    const to = at + token.length;
    if (!kept[i]) {
      const last = spans[spans.length - 1];
      if (last?.to === at) last.to = to;
      else spans.push({ from: at, to });
    }
    at = to;
  });
  return spans;
}

export function wordDiff(before: string, after: string): WordDiff | null {
  if (before.length > MAX_LINE || after.length > MAX_LINE) return null;
  const old = before.match(WORD) ?? [];
  const next = after.match(WORD) ?? [];
  const kept = commonTokens(old, next);
  if (!kept) return null;
  const longest = Math.max(visibleLength(before), visibleLength(after));
  const common = visibleLength(old.filter((_, i) => kept[0][i]).join(""));
  if (longest === 0 || common / longest < MIN_COMMON) return null;
  return { old: changedSpans(old, kept[0]), new: changedSpans(next, kept[1]) };
}

const partners = new WeakMap<Hunk, Map<DiffLine, DiffLine>>();
const marks = new WeakMap<DiffLine, TextSpan[]>();
const NO_MARKS: TextSpan[] = [];

function partnersOf(chunk: Hunk): Map<DiffLine, DiffLine> {
  let found = partners.get(chunk);
  if (!found) {
    found = new Map();
    for (const { left, right } of pairLines(chunk.body)) {
      if (!left || !right || left === right) continue;
      found.set(left, right);
      found.set(right, left);
    }
    partners.set(chunk, found);
  }
  return found;
}

export function marksOf(line: DiffLine): TextSpan[] {
  return marks.get(line) ?? NO_MARKS;
}

export function carryMarks(from: DiffLine, to: DiffLine): void {
  const found = marks.get(from);
  if (found) marks.set(to, found);
}

export function needsMarks(chunk: Hunk, line: DiffLine): boolean {
  return !marks.has(line) && partnersOf(chunk).has(line);
}

export function computeMarks(chunk: Hunk, line: DiffLine): void {
  const partner = partnersOf(chunk).get(line);
  if (!partner || marks.has(line)) return;
  const [old, next] = line.type === "remove" ? [line, partner] : [partner, line];
  const diff = wordDiff(old.content, next.content);
  marks.set(old, diff?.old ?? NO_MARKS);
  marks.set(next, diff?.new ?? NO_MARKS);
}
