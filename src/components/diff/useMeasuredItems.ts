import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { flushSync } from "react-dom";
import { diffMetrics } from "@/components/diff/diffMetrics";
import type { HeightTable, MeasuredHeights } from "@/lib/diffLayout";

interface Stamp {
  width: number;
  charWidth: number;
  scale: number;
}

interface Measured extends Stamp {
  heights: MeasuredHeights;
}

const NONE: MeasuredHeights = new Map();

/// A measured height holds only until the width, the character width or the text size changes.
const sameStamp = (a: Stamp, b: Stamp) => a.width === b.width && a.charWidth === b.charWidth && a.scale === b.scale;

export function useMeasuredItems(contentRef: RefObject<HTMLDivElement | null>, stamp: Stamp) {
  const { width, charWidth, scale } = stamp;
  const [measured, setMeasured] = useState<Measured>({ width, charWidth, scale, heights: NONE });
  const heights = sameStamp(measured, stamp) ? measured.heights : NONE;
  const tableRef = useRef<HeightTable | null>(null);
  const observers = useRef(new Map<Element, () => void>());
  const measureRef = useRef(() => {});

  const mountedItems = () => [
    ...(contentRef.current?.querySelectorAll<HTMLElement>(":scope > [data-diff-item]") ?? []),
  ];

  measureRef.current = () => {
    const table = tableRef.current;
    if (!table) return;
    const changed = mountedItems().flatMap((el) => {
      const at = table.items.findIndex((item) => item.key === el.dataset.diffItem);
      const height = at < 0 ? null : diffMetrics.itemHeight(el);
      if (height === null || Math.abs(height - (table.offsets[at + 1] - table.offsets[at])) < 0.5) return [];
      return [{ item: table.items[at], height }];
    });
    if (changed.length === 0) return;
    setMeasured((current) => {
      const kept = sameStamp(current, stamp) ? current.heights : NONE;
      const next = new Map(kept);
      for (const entry of changed) next.set(entry.item.key, entry);
      return { width, charWidth, scale, heights: next };
    });
  };

  useLayoutEffect(() => {
    const elements = new Set<Element>(mountedItems());
    for (const [el, stop] of observers.current) {
      if (elements.has(el)) continue;
      stop();
      observers.current.delete(el);
    }
    for (const el of elements) {
      if (observers.current.has(el)) continue;
      const remeasure = () => flushSync(() => measureRef.current());
      observers.current.set(el, diffMetrics.observe(el, remeasure));
    }
    measureRef.current();
  });

  useLayoutEffect(() => {
    const active = observers.current;
    return () => {
      for (const stop of active.values()) stop();
      active.clear();
    };
  }, []);

  return { heights, tableRef };
}
