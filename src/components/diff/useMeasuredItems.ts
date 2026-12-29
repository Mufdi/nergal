import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { flushSync } from "react-dom";
import { diffMetrics } from "@/components/diff/diffMetrics";
import type { HeightTable, MeasuredHeights } from "@/lib/diffLayout";

interface Stamp {
  width: number;
  scale: number;
}

interface Measured extends Stamp {
  heights: MeasuredHeights;
}

const NONE: MeasuredHeights = new Map();

/// A measured height holds only until the width or the text size changes.
export function useMeasuredItems(contentRef: RefObject<HTMLDivElement | null>, { width, scale }: Stamp) {
  const [measured, setMeasured] = useState<Measured>({ width, scale, heights: NONE });
  const heights = measured.width === width && measured.scale === scale ? measured.heights : NONE;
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
      const kept = current.width === width && current.scale === scale ? current.heights : NONE;
      const next = new Map(kept);
      for (const entry of changed) next.set(entry.item.key, entry);
      return { width, scale, heights: next };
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
