import type { CellSnapshot } from "@/lib/types";
import { cellSpan, ownerCol } from "./cellSpan";

export type LinkKind = "url" | "fileuri" | "path";

export interface LinkSpan {
  row: number;
  startCol: number;
  endCol: number;
}

export interface DetectedLink {
  start: number;
  end: number;
  kind: LinkKind;
  text: string;
}

export interface LinkMatch {
  kind: LinkKind;
  text: string;
  spans: LinkSpan[];
}

export interface PathSuffix {
  name: string;
  line: number | null;
  col: number | null;
}

const MAX_LINK_CHARS = 4096;
const URL_PATTERN = /(?:https?|file):\/\/[^\s<>"'`]+/gi;
const PATH_PATTERN = /([A-Za-z0-9_./@+~%#()[\]-]+)((?::\d+){1,2})?/g;
const TRAILING_PUNCT = /[.,;:!?]$/;
const PAIRS: Record<string, string> = { ")": "(", "]": "[", "}": "{" };
const OPENERS = new Set(["(", "[", "{"]);

function count(text: string, ch: string): number {
  let n = 0;
  for (const c of text) if (c === ch) n += 1;
  return n;
}

function trimUrl(raw: string): string {
  let text = raw;
  for (;;) {
    const last = text[text.length - 1];
    if (last !== undefined && TRAILING_PUNCT.test(last)) {
      text = text.slice(0, -1);
      continue;
    }
    const opener = last === undefined ? undefined : PAIRS[last];
    if (opener !== undefined && count(text, last as string) > count(text, opener)) {
      text = text.slice(0, -1);
      continue;
    }
    return text;
  }
}

function closesAtEnd(text: string): boolean {
  const open = text[0];
  const close = Object.keys(PAIRS).find((c) => PAIRS[c] === open);
  if (close === undefined || text[text.length - 1] !== close || text.length < 2) return false;
  let depth = 0;
  for (let i = 0; i < text.length; i += 1) {
    if (text[i] === open) depth += 1;
    else if (text[i] === close) depth -= 1;
    if (depth === 0) return i === text.length - 1;
  }
  return false;
}

function trimPathBody(raw: string): { text: string; offset: number; trimmedEnd: boolean } {
  let text = raw;
  let offset = 0;
  let trimmedEnd = false;
  for (;;) {
    const first = text[0];
    if (first !== undefined && OPENERS.has(first) && closesAtEnd(text)) {
      text = text.slice(1, -1);
      offset += 1;
      trimmedEnd = true;
      continue;
    }
    if (first !== undefined && OPENERS.has(first)) {
      const closer = Object.keys(PAIRS).find((c) => PAIRS[c] === first) as string;
      if (count(text, first) > count(text, closer)) {
        text = text.slice(1);
        offset += 1;
        continue;
      }
    }
    const last = text[text.length - 1];
    if (last !== undefined && TRAILING_PUNCT.test(last)) {
      text = text.slice(0, -1);
      trimmedEnd = true;
      continue;
    }
    const opener = last === undefined ? undefined : PAIRS[last];
    if (opener !== undefined && count(text, last as string) > count(text, opener)) {
      text = text.slice(0, -1);
      trimmedEnd = true;
      continue;
    }
    return { text, offset, trimmedEnd };
  }
}

function isPathShaped(body: string, hasSuffix: boolean): boolean {
  if (body.startsWith("~") || !/[A-Za-z0-9_]/.test(body)) return false;
  if (body.includes("/")) return true;
  return hasSuffix && /\.[A-Za-z0-9]+$/.test(body);
}

export function rowChain(wrapped: boolean[], row: number, rows: number): { first: number; last: number } {
  let first = row;
  while (first > 0 && wrapped[first - 1]) first -= 1;
  let last = row;
  while (last < rows - 1 && wrapped[last]) last += 1;
  return { first, last };
}

export function chainText(
  grid: CellSnapshot[][],
  first: number,
  last: number,
): { text: string; map: { row: number; col: number }[] } {
  let text = "";
  const map: { row: number; col: number }[] = [];
  for (let row = first; row <= last; row += 1) {
    const cells = grid[row];
    if (!cells) continue;
    for (let col = 0; col < cells.length; col += 1) {
      const ch = cells[col].ch;
      text += ch;
      for (let i = 0; i < ch.length; i += 1) map.push({ row, col });
    }
  }
  return { text, map };
}

export function detectLinks(text: string): DetectedLink[] {
  const found: DetectedLink[] = [];
  for (const m of text.matchAll(URL_PATTERN)) {
    const trimmed = trimUrl(m[0]);
    if (trimmed.length > MAX_LINK_CHARS || trimmed.length <= m[0].indexOf("//") + 2) continue;
    const start = m.index;
    found.push({
      start,
      end: start + trimmed.length,
      kind: trimmed.toLowerCase().startsWith("file:") ? "fileuri" : "url",
      text: trimmed,
    });
  }
  const urls = [...found];

  for (const m of text.matchAll(PATH_PATTERN)) {
    const rawStart = m.index;
    const body = trimPathBody(m[1]);
    const suffix = body.trimmedEnd ? "" : (m[2] ?? "");
    if (!isPathShaped(body.text, suffix !== "")) continue;
    const start = rawStart + body.offset;
    if (urls.some((u) => start >= u.start && start < u.end)) continue;
    const full = body.text + suffix;
    if (full.length > MAX_LINK_CHARS) continue;
    found.push({ start, end: start + full.length, kind: "path", text: full });
  }
  return found.sort((a, b) => a.start - b.start);
}

export function linkAtCell(
  grid: CellSnapshot[][],
  wrapped: boolean[],
  row: number,
  col: number,
): LinkMatch | null {
  const cells = grid[row];
  if (!cells) return null;
  const { first, last } = rowChain(wrapped, row, grid.length);
  const { text, map } = chainText(grid, first, last);
  const target = ownerCol(cells, col);

  for (const link of detectLinks(text)) {
    const covered = map.slice(link.start, link.end);
    if (!covered.some((p) => p.row === row && p.col === target)) continue;
    const byRow = new Map<number, { startCol: number; endCol: number }>();
    for (const p of covered) {
      const span = byRow.get(p.row);
      if (!span) byRow.set(p.row, { startCol: p.col, endCol: p.col });
      else {
        span.startCol = Math.min(span.startCol, p.col);
        span.endCol = Math.max(span.endCol, p.col);
      }
    }
    const spans: LinkSpan[] = [...byRow.entries()].map(([r, s]) => ({
      row: r,
      startCol: s.startCol,
      endCol: s.endCol + cellSpan(grid[r], s.endCol) - 1,
    }));
    return { kind: link.kind, text: link.text, spans };
  }
  return null;
}

export function splitPathSuffix(token: string): PathSuffix {
  const m = /^(.+?):(\d+)(?::(\d+))?$/.exec(token);
  if (!m) return { name: token, line: null, col: null };
  return { name: m[1], line: Number(m[2]), col: m[3] === undefined ? null : Number(m[3]) };
}
