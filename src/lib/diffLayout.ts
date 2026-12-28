import { pairLines, type DiffChunk } from "@/lib/diffModel";
import type { DiffLine } from "@/lib/prDiff";

export const ROW_HEIGHT = 18;
export const SEPARATOR_HEIGHT = 28;
export const BLOCK_ROWS = 50;
const OVERSCAN = 0.25;
const TAB_STOP = 4;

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
}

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

function rowHeight(row: DiffRowData, scale: number): number {
  return (row.kind === "separator" ? SEPARATOR_HEIGHT : ROW_HEIGHT) * scale;
}

export function heightTable(items: DiffItem[], scale: number): HeightTable {
  const offsets = [0];
  let total = 0;
  for (const item of items) {
    if (item.kind === "note") total += item.height * scale;
    else for (const row of item.rows) total += rowHeight(row, scale);
    offsets.push(total);
  }
  return { items, offsets, total, scale };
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
      const height = rowHeight(row, table.scale);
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
      y += rowHeight(row, table.scale);
    }
  }
  return separator;
}

export function columnsOf(text: string): number {
  let columns = 0;
  for (const char of text) columns += char === "\t" ? TAB_STOP - (columns % TAB_STOP) : 1;
  return columns;
}
