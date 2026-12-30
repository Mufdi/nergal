import {
  memo,
  useCallback,
  useEffect,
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
import { ChevronRight } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { DiffRow } from "@/components/diff/DiffRow";
import { withHiddenMarks } from "@/components/diff/HiddenChars";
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
  lineRowsBetween,
  refreshedTop,
  SEPARATOR_HEIGHT,
  separatorTop,
  visibleItems,
  type BlockItem,
} from "@/lib/diffLayout";
import { colourAhead } from "@/lib/diffHighlight";
import type { DiffChunk } from "@/lib/diffModel";
import { panelTextScaleAtom } from "@/stores/textSizeAtoms";

export interface DiffRowsHandle {
  scrollToChunk: (chunk: number, align?: "start" | "center") => void;
  /// Scrolls the chunk to the top unless its whole note is already in view.
  revealNote: (chunk: number) => void;
}

export interface DiffNote {
  /// Computed height at text size 100.
  height: number;
  node: ReactNode;
  /// Stays mounted out of view, so that typed text, focus and caret survive.
  pinned?: boolean;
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
  /// Makes the chevron of a separator a button.
  onToggleCollapse?: (chunk: number) => void;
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
  onToggle?: (chunk: number) => void;
}

function CollapseButton({ collapsed, onToggle }: { collapsed: boolean; onToggle: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            aria-label={collapsed ? "Expand chunk" : "Collapse chunk"}
            onClick={(e) => {
              e.stopPropagation();
              onToggle();
              e.currentTarget.blur();
            }}
            className="flex size-4 shrink-0 items-center justify-center rounded text-muted-foreground/70 hover:bg-secondary"
          />
        }
      >
        <ChevronRight size={10} className={`transition-transform ${collapsed ? "" : "rotate-90"}`} />
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">
        {collapsed ? "Expand (Space)" : "Collapse (Space)"}
      </TooltipContent>
    </Tooltip>
  );
}

export function Separator({ chunk, active, collapsed, onSelect, slot, onToggle }: SeparatorProps) {
  return (
    <div
      data-diff-row="separator"
      data-chunk={chunk.index}
      data-active={active}
      onClick={() => onSelect(chunk.index)}
      style={{ height: `calc(${SEPARATOR_HEIGHT}px * var(--panel-text-scale, 1))` }}
      className={`sticky left-0 flex w-[var(--diff-view-width)] cursor-pointer items-center gap-1 whitespace-nowrap border-y border-l-2 px-2 transition-colors ${
        active
          ? "border-y-primary/60 border-l-primary bg-primary/20"
          : "border-y-border/40 border-l-transparent bg-secondary/40 hover:bg-secondary/70"
      }`}
    >
      {onToggle ? (
        <CollapseButton collapsed={collapsed} onToggle={() => onToggle(chunk.index)} />
      ) : (
        <ChevronRight
          size={10}
          className={`shrink-0 text-muted-foreground/60 transition-transform ${collapsed ? "" : "rotate-90"}`}
        />
      )}
      <span className={`truncate text-[10px] ${active ? "text-foreground" : "text-foreground/70"}`}>
        {withHiddenMarks(chunkTitle(chunk))}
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
  onToggleCollapse?: (chunk: number) => void;
}

const Block = memo(function Block({
  item,
  active,
  onSelectChunk,
  separatorSlot,
  onToggleCollapse,
}: BlockProps) {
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
            onToggle={onToggleCollapse}
          />
        ) : (
          <DiffRow key={i} chunk={item.chunk} row={row} />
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
  onToggleCollapse,
  separatorSlot,
  note,
}: DiffRowsProps) {
  const scale = useAtomValue(panelTextScaleAtom) / 100;
  const items = useMemo(
    () => buildItems(chunks, split, collapsed, note && ((chunk) => note(chunk)?.height ?? null)),
    [chunks, split, collapsed, note],
  );
  const pinnedNotes = useMemo(
    () => items.flatMap((item, i) => (item.kind === "note" && note?.(item.chunk)?.pinned ? [i] : [])),
    [items, note],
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
  const measured = useMeasuredItems(contentRef, { width: view.width, charWidth: view.charWidth, scale });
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
  const onScreen = () => {
    const el = scrollRef.current;
    if (!el) return { first: 0, end: 0 };
    return lineRowsBetween(table, el.scrollTop, el.scrollTop + diffMetrics.viewport(el).height);
  };
  const { lockSide, startDrag, keepInList } = useDiffSelection({ contentRef, items, split, activeView, onScreen });

  // The DOM clamps scrollTop as soon as the content shrinks, so the place to restore is kept here.
  const topRef = useRef(0);
  const shownRef = useRef({ table, chunks, source });
  // A view that grows with its content reports the whole diff as its height.
  const rangeHeight = Math.min(view.height || window.innerHeight, window.innerHeight);

  // Unmounting the rows of a selection end or of the focused element would drop them.
  function rangeAt(top: number): number[] {
    const range = new Set([...visibleItems(table, top, rangeHeight), ...pinnedNotes]);
    const content = contentRef.current;
    if (content) {
      const selection = window.getSelection();
      for (const node of [selection?.anchorNode, selection?.focusNode, document.activeElement]) {
        const key = itemKeyAt(content, node);
        const at = key === null ? -1 : table.items.findIndex((item) => item.key === key);
        if (at >= 0) range.add(at);
      }
    }
    return [...range].sort((a, b) => a - b);
  }
  // Not `view.top`: a scroll that mounts nothing new leaves it behind, and the pins can change.
  const mounted = rangeAt(topRef.current);

  const moveTo = useCallback(
    (top: number) => {
      const el = scrollRef.current;
      if (el) el.scrollTop = top;
      topRef.current = top;
      // Also for an unchanged `view.top`: a scroll that mounted nothing new left it behind.
      setView((current) => ({ ...current, top }));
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
    if (previous.source !== source) queuedRef.current = null;
    if (el && previous.source !== source) el.scrollLeft = 0;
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

  // A held key asks for chunks faster than some machines mount them. A mount is followed by a
  // pause as long as it took, so the keys that queued up are handled instead of piling up.
  const repeatRef = useRef(false);
  const busyRef = useRef(false);
  const frameRef = useRef(0);
  const timerRef = useRef(0);
  const queuedRef = useRef<{ chunk: number; align: "start" | "center" } | null>(null);
  const scrollNowRef = useRef<DiffRowsHandle["scrollToChunk"]>(() => {});
  const mountQueued = useCallback(function mount() {
    const queued = queuedRef.current;
    queuedRef.current = null;
    busyRef.current = queued !== null;
    if (!queued) return;
    const start = performance.now();
    flushSync(() => scrollNowRef.current(queued.chunk, queued.align));
    // A timer set from a frame callback runs after that frame is painted.
    frameRef.current = requestAnimationFrame(() => {
      timerRef.current = window.setTimeout(() => {
        timerRef.current = window.setTimeout(mount, performance.now() - start);
      });
    });
  }, []);

  useEffect(() => {
    // In the capture phase and set up before the view's own key handler, which stops the event.
    const press = (e: KeyboardEvent) => void (repeatRef.current = e.repeat);
    const release = () => void (repeatRef.current = false);
    const stopPause = () => {
      cancelAnimationFrame(frameRef.current);
      clearTimeout(timerRef.current);
    };
    // The key is up, so nothing else is queued behind the last chunk.
    const lift = () => {
      release();
      if (!queuedRef.current) return;
      stopPause();
      mountQueued();
    };
    window.addEventListener("keydown", press, true);
    window.addEventListener("keyup", lift, true);
    window.addEventListener("mousedown", release, true);
    return () => {
      window.removeEventListener("keydown", press, true);
      window.removeEventListener("keyup", lift, true);
      window.removeEventListener("mousedown", release, true);
      stopPause();
      busyRef.current = false;
    };
  }, [mountQueued]);

  // A request can arrive before the view has a size, for instance right after it mounts.
  const pendingRef = useRef<{ chunk: number; align: "start" | "center" } | null>(null);
  const scrollNow = useCallback(
    (chunk: number, align: "start" | "center" = "start") => {
      const el = scrollRef.current;
      const separator = separatorTop(table, chunk);
      if (!el || separator === null) return;
      const { height } = diffMetrics.viewport(el);
      pendingRef.current = height === 0 ? { chunk, align } : null;
      if (height === 0) return;
      const centring = align === "center" ? (height - SEPARATOR_HEIGHT * table.scale) / 2 : 0;
      moveTo(clampTop(separator - centring, table.total, height));
    },
    [table, moveTo, scrollRef],
  );
  scrollNowRef.current = scrollNow;

  const scrollToChunk = useCallback(
    (chunk: number, align: "start" | "center" = "start") => {
      queuedRef.current = repeatRef.current ? { chunk, align } : null;
      if (!repeatRef.current) return scrollNowRef.current(chunk, align);
      if (busyRef.current) return;
      busyRef.current = true;
      frameRef.current = requestAnimationFrame(mountQueued);
    },
    [mountQueued],
  );

  useLayoutEffect(() => {
    const pending = pendingRef.current;
    if (pending && view.height) scrollNow(pending.chunk, pending.align);
  }, [view.height, scrollNow]);

  const travelRef = useRef<{ chunk: number; direction: 1 | -1 }>({ chunk: activeChunk, direction: 1 });
  useEffect(() => {
    const travel = travelRef.current;
    if (activeChunk !== travel.chunk) travel.direction = activeChunk > travel.chunk ? 1 : -1;
    travel.chunk = activeChunk;
    return colourAhead(chunks, activeChunk, travel.direction);
  }, [chunks, activeChunk]);

  useImperativeHandle(
    ref,
    () => ({
      scrollToChunk,
      revealNote(chunk) {
        const el = scrollRef.current;
        const at = table.items.findIndex((item) => item.kind === "note" && item.chunk.index === chunk);
        if (!el || at < 0) return;
        const { height } = diffMetrics.viewport(el);
        if (table.offsets[at] >= el.scrollTop && table.offsets[at + 1] <= el.scrollTop + height) return;
        scrollToChunk(chunk);
      },
    }),
    [table, scrollToChunk, scrollRef],
  );

  function handleScroll() {
    const el = scrollRef.current;
    if (!el) return;
    const top = el.scrollTop;
    topRef.current = top;
    const next = rangeAt(top);
    if (next.length !== mounted.length || next.some((item, i) => item !== mounted[i])) {
      // Committed before the frame is painted, or the new area shows blank.
      flushSync(() => setView((current) => ({ ...current, top })));
    }
    keepInList();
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
          onToggleCollapse={onToggleCollapse}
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
          if (e.button === 0) startDrag();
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
