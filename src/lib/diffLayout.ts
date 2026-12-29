import { pairLines, type DiffChunk } from "@/lib/diffModel";
import type { DiffLine } from "@/lib/prDiff";

export const ROW_HEIGHT = 18;
export const SEPARATOR_HEIGHT = 28;
export const BLOCK_ROWS = 50;
const OVERSCAN = 0.25;
const TAB_STOP = 4;
// East Asian wide and fullwidth ranges plus emoji take two cells of a monospace grid.
const WIDE =
  /[\u1100-\u115f\u2e80-\u303e\u3041-\u33ff\u3400-\u4dbf\u4e00-\u9fff\ua000-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe4f\uff00-\uff60\uffe0-\uffe6\u{20000}-\u{3fffd}]|\p{Emoji_Presentation}/u;
const FIRST_WIDE = "\u1100";
const PLAIN = /^[\x20-\x7e]*$/;

export type DiffRowData =
  | { kind: "separator" }
  | { kind: "line"; line: DiffLine }
  | { kind: "pair"; left: DiffLine | null; right: DiffLine | null };

export interface BlockItem {
  kind: "block";
  key: string;
  chunk: DiffChunk;
  collapsed: boolean;
  rows: DiffRowData[];
}

export interface NoteItem {
  kind: "note";
  key: string;
  chunk: DiffChunk;
  /// Used until the mounted note reports its own, at text size 100.
  height: number;
}

export type DiffItem = BlockItem | NoteItem;

export interface HeightTable {
  items: DiffItem[];
  /// Top of each item, plus the total as the last entry.
  offsets: number[];
  total: number;
  scale: number;
  /// Columns that fit in one split cell; null when lines do not wrap.
  cellColumns: number | null;
}

export type MeasuredHeights = ReadonlyMap<string, { item: DiffItem; height: number }>;

export interface Anchor {
  chunk: DiffChunk;
  /// Null for the separator of the chunk.
  line: DiffLine | null;
  /// Distance from the view top to the row top.
  offset: number;
}

// Cached per chunk so that a block keeps its identity, and is not rendered again, when
// another chunk collapses.
const blockCache = new WeakMap<DiffChunk, Map<string, BlockItem[]>>();

function chunkBlocks(chunk: DiffChunk, split: boolean, collapsed: boolean, noted: boolean): BlockItem[] {
  let cache = blockCache.get(chunk);
  if (!cache) blockCache.set(chunk, (cache = new Map()));
  const variant = `${split}:${collapsed}:${noted}`;
  const cached = cache.get(variant);
  if (cached) return cached;

  const rows: DiffRowData[] = [{ kind: "separator" }];
  if (!collapsed) {
    if (split) for (const pair of pairLines(chunk.body)) rows.push({ kind: "pair", ...pair });
    else for (const line of chunk.body) rows.push({ kind: "line", line });
  }
  const blocks: BlockItem[] = [];
  const add = (suffix: string, part: DiffRowData[]) => {
    if (part.length === 0) return;
    const key = `${chunk.ownFile}:${chunk.oldStart}:${suffix}`;
    blocks.push({ kind: "block", key, chunk, collapsed, rows: part });
  };
  for (let i = 0; i < rows.length; i += BLOCK_ROWS) {
    const part = rows.slice(i, i + BLOCK_ROWS);
    const n = i / BLOCK_ROWS;
    if (i === 0 && noted) {
      add(`${n}`, part.slice(0, 1));
      add(`${n}+`, part.slice(1));
    } else add(`${n}`, part);
  }
  cache.set(variant, blocks);
  return blocks;
}

export function buildItems(
  chunks: DiffChunk[],
  split: boolean,
  collapsed: ReadonlySet<number>,
  noteHeight?: (chunk: DiffChunk) => number | null,
): DiffItem[] {
  return chunks.flatMap((chunk) => {
    const height = noteHeight?.(chunk) ?? null;
    const blocks = chunkBlocks(chunk, split, collapsed.has(chunk.index), height !== null);
    if (height === null) return blocks;
    const note: NoteItem = { kind: "note", key: `note:${chunk.index}`, chunk, height };
    return [blocks[0], note, ...blocks.slice(1)];
  });
}

const lineColumns = new WeakMap<DiffLine, number>();

function wraps(line: DiffLine | null, cellColumns: number): number {
  if (!line) return 1;
  let columns = lineColumns.get(line);
  if (columns === undefined) lineColumns.set(line, (columns = columnsOf(line.content)));
  return Math.max(1, Math.ceil(columns / cellColumns));
}

function rowHeight(row: DiffRowData, scale: number, cellColumns: number | null): number {
  if (row.kind === "separator") return SEPARATOR_HEIGHT * scale;
  if (row.kind === "line" || cellColumns === null) return ROW_HEIGHT * scale;
  return ROW_HEIGHT * scale * Math.max(wraps(row.left, cellColumns), wraps(row.right, cellColumns));
}

const blockHeights = new WeakMap<BlockItem, { scale: number; cellColumns: number | null; height: number }>();

function blockHeight(item: BlockItem, scale: number, cellColumns: number | null): number {
  const cached = blockHeights.get(item);
  if (cached && cached.scale === scale && cached.cellColumns === cellColumns) return cached.height;
  const height = item.rows.reduce((sum, row) => sum + rowHeight(row, scale, cellColumns), 0);
  blockHeights.set(item, { scale, cellColumns, height });
  return height;
}

function measuredHeight(measured: MeasuredHeights | undefined, item: DiffItem): number | undefined {
  const entry = measured?.get(item.key);
  if (!entry) return undefined;
  // A collapsed block reuses the key of the expanded one, and a note changes height once saved.
  const same =
    item.kind === "block"
      ? entry.item === item
      : entry.item.kind === "note" && entry.item.chunk === item.chunk && entry.item.height === item.height;
  return same ? entry.height : undefined;
}

export function heightTable(
  items: DiffItem[],
  scale: number,
  cellColumns: number | null = null,
  measured?: MeasuredHeights,
): HeightTable {
  const offsets = [0];
  let total = 0;
  for (const item of items) {
    total +=
      measuredHeight(measured, item) ??
      (item.kind === "note" ? item.height * scale : blockHeight(item, scale, cellColumns));
    offsets.push(total);
  }
  return { items, offsets, total, scale, cellColumns };
}

function itemAt({ items, offsets }: HeightTable, y: number): number {
  let low = 0;
  let high = items.length - 1;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (offsets[middle + 1] > y) high = middle;
    else low = middle + 1;
  }
  return low;
}

export function visibleItems(table: HeightTable, top: number, height: number): number[] {
  const from = top - OVERSCAN * height;
  const to = top + (1 + OVERSCAN) * height;
  const visible: number[] = [];
  for (let i = itemAt(table, from); i < table.items.length && table.offsets[i] < to; i++) {
    visible.push(i);
  }
  return visible;
}

/// The line rows that show between two heights, as boundaries in the count of all line rows.
export function lineRowsBetween(table: HeightTable, from: number, to: number): { first: number; end: number } {
  let first = 0;
  let end = 0;
  table.items.forEach((item, i) => {
    if (item.kind !== "block") return;
    let y = table.offsets[i];
    for (const row of item.rows) {
      const height = rowHeight(row, table.scale, table.cellColumns);
      if (row.kind !== "separator") {
        if (y + height <= from) first++;
        if (y < to) end++;
      }
      y += height;
    }
  });
  return { first, end };
}

export function clampTop(top: number, total: number, height: number): number {
  return Math.max(0, Math.min(top, total - height));
}

export function separatorTop({ items, offsets }: HeightTable, chunk: number): number | null {
  const at = items.findIndex((item) => item.chunk.index === chunk);
  return at < 0 ? null : offsets[at];
}

export function anchorAt(table: HeightTable, top: number): Anchor | null {
  for (let i = itemAt(table, top); i < table.items.length; i++) {
    const item = table.items[i];
    if (item.kind !== "block") continue;
    let y = table.offsets[i];
    for (const row of item.rows) {
      const height = rowHeight(row, table.scale, table.cellColumns);
      if (y + height > top) {
        const line = row.kind === "line" ? row.line : row.kind === "pair" ? (row.left ?? row.right) : null;
        return { chunk: item.chunk, line, offset: y - top };
      }
      y += height;
    }
  }
  return null;
}

/// View top that puts the anchor back in place; a hidden line gives way to its separator.
/// Null when the chunk is gone.
export function anchorTop(table: HeightTable, { chunk, line, offset }: Anchor): number | null {
  let separator: number | null = null;
  for (let i = 0; i < table.items.length; i++) {
    const item = table.items[i];
    if (item.chunk !== chunk || item.kind !== "block") continue;
    let y = table.offsets[i];
    for (const row of item.rows) {
      if (row.kind === "separator") {
        if (line === null) return y - offset;
        separator = y;
      } else if (row.kind === "line" ? row.line === line : row.left === line || row.right === line) {
        return y - offset;
      }
      y += rowHeight(row, table.scale, table.cellColumns);
    }
  }
  return separator;
}

interface PlacedRow {
  y: number;
  height: number;
  keys: string[];
}

function lineKey(chunk: DiffChunk, line: DiffLine): string {
  return JSON.stringify([chunk.ownFile, line.type, line.oldNum, line.content]);
}

function placedRows(table: HeightTable): PlacedRow[] {
  const placed: PlacedRow[] = [];
  table.items.forEach((item, i) => {
    if (item.kind !== "block") return;
    let y = table.offsets[i];
    for (const row of item.rows) {
      const height = rowHeight(row, table.scale, table.cellColumns);
      const lines = row.kind === "line" ? [row.line] : row.kind === "pair" ? [row.left, row.right] : [];
      const keys = new Set(lines.flatMap((line) => (line ? [lineKey(item.chunk, line)] : [])));
      placed.push({ y, height, keys: [...keys] });
      y += height;
    }
  });
  return placed;
}

function keyPlaces(rows: PlacedRow[]): Map<string, { y: number; count: number }> {
  const places = new Map<string, { y: number; count: number }>();
  for (const { y, keys } of rows) {
    for (const key of keys) places.set(key, { y, count: (places.get(key)?.count ?? 0) + 1 });
  }
  return places;
}

/// View top after the diff was read again: the line nearest to the old top that is unique in
/// both reads keeps its place. Null when no line qualifies.
export function refreshedTop(previous: HeightTable, next: HeightTable, top: number): number | null {
  const before = placedRows(previous);
  const at = before.findIndex((row) => row.y + row.height > top);
  if (at < 0) return null;
  const old = keyPlaces(before);
  const fresh = keyPlaces(placedRows(next));
  for (let distance = 0; at + distance < before.length || at - distance >= 0; distance++) {
    for (const row of [before[at + distance], before[at - distance]]) {
      for (const key of row?.keys ?? []) {
        const place = fresh.get(key);
        if (old.get(key)?.count === 1 && place?.count === 1) return place.y - (row.y - top);
      }
    }
  }
  return null;
}

export function columnsOf(text: string): number {
  // Every line of a diff is measured before the first paint, and WIDE is slow on each character.
  if (PLAIN.test(text)) return text.length;
  let columns = 0;
  for (const char of text) {
    if (char === "\t") columns += TAB_STOP - (columns % TAB_STOP);
    else columns += char >= FIRST_WIDE && WIDE.test(char) ? 2 : 1;
  }
  return columns;
}
