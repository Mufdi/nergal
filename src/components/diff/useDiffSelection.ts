import { useEffect, useRef, type RefObject } from "react";
import { cellSideAt, selectionText } from "@/components/diff/diffSelection";
import type { DiffItem } from "@/lib/diffLayout";

interface Options {
  contentRef: RefObject<HTMLDivElement | null>;
  items: DiffItem[];
  split: boolean;
  activeView: boolean;
  onScreen: () => { first: number; end: number };
}

const TEXT_FIELD = "input, textarea, [contenteditable]:not([contenteditable='false'])";

export function useDiffSelection(options: Options): { lockSide: (target: Node) => void } {
  const latest = useRef(options);
  latest.current = options;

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
    return () => {
      document.removeEventListener("selectionchange", handleSelectionChange);
      document.removeEventListener("copy", handleCopy);
    };
  }, []);

  return { lockSide };
}
