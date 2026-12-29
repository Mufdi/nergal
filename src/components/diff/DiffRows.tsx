import {
  memo,
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
  type Ref,
  type RefObject,
} from "react";
import { flushSync } from "react-dom";
import { useAtomValue } from "jotai";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { DiffRow } from "@/components/diff/DiffRow";
import { diffMetrics, diffProbe, type DiffViewport } from "@/components/diff/diffMetrics";
import { itemKeyAt } from "@/components/diff/diffSelection";
import { useDiffSelection } from "@/components/diff/useDiffSelection";
import { useMeasuredItems } from "@/components/diff/useMeasuredItems";
import {
  anchorAt,
  anchorTop,
  buildItems,
  clampTop,
  columnsOf,
  heightTable,
  refreshedTop,
  SEPARATOR_HEIGHT,
  separatorTop,
  visibleItems,
  type BlockItem,
} from "@/lib/diffLayout";
import type { DiffChunk } from "@/lib/diffModel";
import { panelTextScaleAtom } from "@/stores/textSizeAtoms";

export interface DiffRowsHandle {
  scrollToChunk: (chunk: number, align?: "start" | "center") => void;
}

export interface DiffNote {
  /// Computed height at text size 100.
  height: number;
  node: ReactNode;
}

interface DiffRowsProps {
  ref?: Ref<DiffRowsHandle>;
  scrollRef: RefObject<HTMLDivElement | null>;
  label: string;
  /// Identity of what is shown. Another one starts at the top; new chunks under the same one
  /// are a refresh and keep the place.
  source: string;
  chunks: DiffChunk[];
  split: boolean;
  activeChunk: number;
  collapsed: ReadonlySet<number>;
  /// True for the one diff view that answers keys and copy.
  activeView: boolean;
  onSelectChunk: (chunk: number) => void;
  /// Both slots have to be stable, or every block renders again.
  separatorSlot?: (chunk: DiffChunk) => ReactNode;
  note?: (chunk: DiffChunk) => DiffNote | null;
}

function chunkTitle(chunk: DiffChunk): string {
  if (chunk.label) return chunk.label;
  return chunk.oldStart <= 1 ? "Start of file" : `Line ${chunk.oldStart}`;
}

// Each split cell: two 4 px paddings and the middle border, rounded up.
const CELL_CHROME = 10;
const PROBE_TEXT = "0".repeat(100);

const plural = (count: number, noun: string) => `${count} ${noun}${count === 1 ? "" : "s"}`;

interface SeparatorProps {
  chunk: DiffChunk;
  active: boolean;
  collapsed: boolean;
  onSelect: (chunk: number) => void;
  slot?: (chunk: DiffChunk) => ReactNode;
}

function Separator({ chunk, active, collapsed, onSelect, slot }: SeparatorProps) {
  return (
    <div
      data-diff-row="separator"
      data-chunk={chunk.index}
      data-active={active}
      onClick={() => onSelect(chunk.index)}
      style={{ height: `calc(${SEPARATOR_HEIGHT}px * var(--panel-text-scale, 1))` }}
      className={`sticky left-0 flex w-[var(--diff-view-width)] cursor-pointer items-center gap-1 whitespace-nowrap border-t px-2 transition-colors ${
        active
          ? "border-t-blue-500/40 border-l-2 border-l-blue-500 bg-blue-500/15"
          : "border-t-border/30 bg-secondary/30 hover:bg-secondary/50"
      }`}
    >
      {collapsed
        ? <ChevronRight size={10} className="shrink-0 text-muted-foreground/60" />
        : <ChevronLeft size={10} className="shrink-0 text-muted-foreground/40" />
      }
      <span className={`truncate text-[10px] ${active ? "text-blue-400" : "text-muted-foreground"}`}>
        {chunkTitle(chunk)}
      </span>
      {chunk.gap > 0 && (
        <span className="ml-2 shrink-0 text-[10px] text-muted-foreground/60">
          {plural(chunk.gap, "unchanged line")}
        </span>
      )}
      {collapsed && (
        <span className="ml-auto shrink-0 text-[10px] text-muted-foreground/50">
          {plural(chunk.body.length, "line")} hidden
        </span>
      )}
      {slot?.(chunk)}
    </div>
  );
}

interface BlockProps {
  item: BlockItem;
  active: boolean;
  onSelectChunk: (chunk: number) => void;
  separatorSlot?: (chunk: DiffChunk) => ReactNode;
}

const Block = memo(function Block({ item, active, onSelectChunk, separatorSlot }: BlockProps) {
  diffProbe.blockRendered(item.key);
  return (
    <div data-diff-item={item.key}>
      {item.rows.map((row, i) =>
        row.kind === "separator" ? (
          <Separator
            key={i}
            chunk={item.chunk}
            active={active}
            collapsed={item.collapsed}
            onSelect={onSelectChunk}
            slot={separatorSlot}
          />
        ) : (
          <DiffRow key={i} row={row} />
        ),
      )}
    </div>
  );
});

export function DiffRows({
  ref,
  scrollRef,
  label,
  source,
  chunks,
  split,
  activeChunk,
  collapsed,
  activeView,
  onSelectChunk,
  separatorSlot,
  note,
}: DiffRowsProps) {
  const scale = useAtomValue(panelTextScaleAtom) / 100;
  const items = useMemo(
    () => buildItems(chunks, split, collapsed, note && ((chunk) => note(chunk)?.height ?? null)),
    [chunks, split, collapsed, note],
  );
  const longestLine = useMemo(
    () =>
      chunks.reduce(
        (longest, chunk) => chunk.body.reduce((max, line) => Math.max(max, columnsOf(line.content)), longest),
        0,
      ),
    [chunks],
  );

  const numberDigits = useMemo(
    () =>
      String(
        chunks.reduce(
          (max, c) => Math.max(max, c.oldStart + c.oldCount - 1, c.newStart + c.newCount - 1),
          1,
        ),
      ).length,
    [chunks],
  );

  const [view, setView] = useState<DiffViewport & { top: number; charWidth: number }>({
    top: 0,
    width: 0,
    height: 0,
    charWidth: 0,
  });
  const contentRef = useRef<HTMLDivElement>(null);
  const probeRef = useRef<HTMLSpanElement>(null);
  const measured = useMeasuredItems(contentRef, { width: view.width, scale });
  const cellColumns =
    split && view.width && view.charWidth
      ? Math.max(
          1,
          Math.floor((view.width / 2 - (numberDigits + 3) * view.charWidth - CELL_CHROME) / view.charWidth),
        )
      : null;
  const table = useMemo(
    () => heightTable(items, scale, cellColumns, measured.heights),
    [items, scale, cellColumns, measured.heights],
  );
  measured.tableRef.current = table;
  const { lockSide } = useDiffSelection({ contentRef, items, split, activeView });

  // The DOM clamps scrollTop as soon as the content shrinks, so the place to restore is kept here.
  const topRef = useRef(0);
  const shownRef = useRef({ table, chunks, source });
  // A view that grows with its content reports the whole diff as its height.
  const rangeHeight = Math.min(view.height || window.innerHeight, window.innerHeight);

  // Rows that hold an end of the selection stay mounted, or the browser drops the selection.
  function rangeAt(top: number): number[] {
    const range = new Set(visibleItems(table, top, rangeHeight));
    const content = contentRef.current;
    const selection = window.getSelection();
    if (content && selection) {
      for (const node of [selection.anchorNode, selection.focusNode]) {
        const key = itemKeyAt(content, node);
        const at = key === null ? -1 : table.items.findIndex((item) => item.key === key);
        if (at >= 0) range.add(at);
      }
    }
    return [...range].sort((a, b) => a - b);
  }
  const mounted = rangeAt(view.top);

  const moveTo = useCallback(
    (top: number) => {
      const el = scrollRef.current;
      if (el) el.scrollTop = top;
      topRef.current = top;
      setView((current) => (current.top === top ? current : { ...current, top }));
    },
    [scrollRef],
  );

  useLayoutEffect(() => {
    const el = scrollRef.current;
    const probe = probeRef.current;
    if (!el || !probe) return;
    const measure = () => {
      const { width, height } = diffMetrics.viewport(el);
      // A hidden panel reports zero; its last real size stays valid.
      if (width === 0 || height === 0) return;
      const measuredChar = diffMetrics.charWidth(probe);
      setView((current) => {
        const charWidth = measuredChar || current.charWidth;
        const same = current.width === width && current.height === height && current.charWidth === charWidth;
        return same ? current : { ...current, width, height, charWidth };
      });
    };
    measure();
    const stops = [el, probe].map((target) => diffMetrics.observe(target, () => flushSync(measure)));
    return () => stops.forEach((stop) => stop());
  }, [scrollRef]);

  useLayoutEffect(() => {
    const previous = shownRef.current;
    shownRef.current = { table, chunks, source };
    const el = scrollRef.current;
    if (previous.table === table || !el) return;
    let top = topRef.current;
    if (previous.source !== source) top = 0;
    else if (previous.chunks !== chunks) top = refreshedTop(previous.table, table, top) ?? top;
    else {
      const anchor = anchorAt(previous.table, top);
      top = (anchor && anchorTop(table, anchor)) ?? top;
    }
    moveTo(clampTop(top, table.total, diffMetrics.viewport(el).height));
  }, [table, chunks, source, moveTo, scrollRef]);

  useImperativeHandle(
    ref,
    () => ({
      scrollToChunk(chunk, align = "start") {
        const el = scrollRef.current;
        const separator = separatorTop(table, chunk);
        if (!el || separator === null) return;
        const { height } = diffMetrics.viewport(el);
        const centring = align === "center" ? (height - SEPARATOR_HEIGHT * table.scale) / 2 : 0;
        moveTo(clampTop(separator - centring, table.total, height));
      },
    }),
    [table, moveTo, scrollRef],
  );

  function handleScroll() {
    const el = scrollRef.current;
    if (!el) return;
    const top = el.scrollTop;
    topRef.current = top;
    const next = rangeAt(top);
    if (next.length === mounted.length && next.every((item, i) => item === mounted[i])) return;
    // Committed before the frame is painted, or the new area shows blank.
    flushSync(() => setView((current) => ({ ...current, top })));
  }

  const content: ReactNode[] = [];
  let covered = 0;
  for (const i of mounted) {
    const item = table.items[i];
    if (table.offsets[i] > covered) {
      content.push(<div key={`gap:${item.key}`} style={{ height: table.offsets[i] - covered }} />);
    }
    content.push(
      item.kind === "block" ? (
        <Block
          key={item.key}
          item={item}
          active={item.rows[0].kind === "separator" && item.chunk.index === activeChunk}
          onSelectChunk={onSelectChunk}
          separatorSlot={separatorSlot}
        />
      ) : (
        <div key={item.key} data-diff-item={item.key} className="sticky left-0 w-[var(--diff-view-width)]">
          {note?.(item.chunk)?.node}
        </div>
      ),
    );
    covered = table.offsets[i + 1];
  }
  if (table.total > covered) content.push(<div key="gap:end" style={{ height: table.total - covered }} />);

  const contentStyle = {
    height: `${table.total}px`,
    // Unmounted rows take no part in layout, so the longest line has to set the scroll width.
    minWidth: split ? undefined : `calc(6rem + ${longestLine + 1}ch)`,
    tabSize: 4,
    "--diff-number-width": `${numberDigits + 1}ch`,
    "--diff-view-width": view.width ? `${view.width}px` : undefined,
  } as CSSProperties;

  return (
    <div
      ref={scrollRef}
      onScroll={handleScroll}
      className="min-h-0 flex-1 overflow-auto outline-none"
      tabIndex={-1}
      data-scrollable
      data-diff-scroller
    >
      <div aria-hidden className="h-0 select-none overflow-hidden font-mono text-[11px]">
        <span ref={probeRef} className="inline-block whitespace-pre">
          {PROBE_TEXT}
        </span>
      </div>
      <div
        ref={contentRef}
        onMouseDown={(e) => {
          if (!e.shiftKey) lockSide(e.target as Node);
        }}
        data-diff-content
        role="region"
        aria-label={label}
        className="font-mono text-[11px] leading-[18px]"
        style={contentStyle}
      >
        {content}
      </div>
    </div>
  );
}
