import { useEffect, useRef, type RefObject } from "react";
import {
  cellSideAt,
  edgePoint,
  itemKeyAt,
  selectionText,
  type SelectionPoint,
} from "@/components/diff/diffSelection";
import type { DiffItem } from "@/lib/diffLayout";

interface Options {
  contentRef: RefObject<HTMLDivElement | null>;
  items: DiffItem[];
  split: boolean;
  activeView: boolean;
  onScreen: () => { first: number; end: number };
}

const TEXT_FIELD = "input, textarea, [contenteditable]:not([contenteditable='false'])";

interface Drag {
  /// Where the end was put when the pointer left the list, and on which side of the anchor.
  placed: SelectionPoint | null;
  below: boolean;
}

interface DiffSelection {
  lockSide: (target: Node) => void;
  startDrag: () => void;
  keepInList: () => void;
}

export function useDiffSelection(options: Options): DiffSelection {
  const latest = useRef(options);
  latest.current = options;
  const dragRef = useRef<Drag | null>(null);

  function startDrag() {
    dragRef.current = { placed: null, below: false };
  }

  // The highlight is the selection, and WebKit does not paint rows that mount inside a selection
  // whose end stays outside. So a drag that leaves the list ends on the last row that shows.
  function keepInList() {
    const drag = dragRef.current;
    const { contentRef, items, onScreen } = latest.current;
    const content = contentRef.current;
    const selection = window.getSelection();
    if (!drag || !content || !selection) return;
    const { anchorNode, anchorOffset, focusNode, focusOffset } = selection;
    if (!anchorNode || !focusNode || !content.contains(anchorNode)) return;
    if (focusNode !== drag.placed?.node || focusOffset !== drag.placed.offset) {
      if (itemKeyAt(content, focusNode) !== null) {
        drag.placed = null;
        return;
      }
      const anchor = document.createRange();
      anchor.setStart(anchorNode, anchorOffset);
      anchor.collapse(true);
      drag.below = anchor.comparePoint(focusNode, focusOffset) > 0;
    }
    const shown = onScreen();
    const point = edgePoint(content, items, drag.below ? shown.end - 1 : shown.first, drag.below);
    if (!point || (point.node === focusNode && point.offset === focusOffset)) return;
    // Recorded first: the change it makes can be reported before the call returns.
    drag.placed = point;
    selection.setBaseAndExtent(anchorNode, anchorOffset, point.node, point.offset);
  }

  function lockSide(target: Node) {
    const { contentRef, split } = latest.current;
    const content = contentRef.current;
    if (!content) return;
    if (split) content.setAttribute("data-copy-side", cellSideAt(content, target));
    else content.removeAttribute("data-copy-side");
  }

  useEffect(() => {
    function handleSelectionChange() {
      const anchor = window.getSelection()?.anchorNode;
      if (anchor) lockSide(anchor);
      keepInList();
    }

    function endDrag() {
      keepInList();
      dragRef.current = null;
    }

    function handleCopy(e: ClipboardEvent) {
      const { contentRef, items, split, activeView, onScreen } = latest.current;
      const content = contentRef.current;
      const selection = window.getSelection();
      if (!activeView || !content || !selection || !e.clipboardData) return;
      if (e.target instanceof Element && e.target.closest(TEXT_FIELD)) return;
      const text = selectionText(content, items, selection, split, onScreen);
      if (text === null) return;
      e.clipboardData.setData("text/plain", text);
      e.preventDefault();
    }

    document.addEventListener("selectionchange", handleSelectionChange);
    document.addEventListener("copy", handleCopy);
    document.addEventListener("mouseup", endDrag, true);
    return () => {
      document.removeEventListener("selectionchange", handleSelectionChange);
      document.removeEventListener("copy", handleCopy);
      document.removeEventListener("mouseup", endDrag, true);
    };
  }, []);

  return { lockSide, startDrag, keepInList };
}
