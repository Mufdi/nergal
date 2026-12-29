import type { DiffItem } from "@/lib/diffLayout";
import type { DiffLine } from "@/lib/prDiff";

export type CopySide = "old" | "new";

/// A place in the line rows of the whole diff; a boundary sits between two rows.
type Position = { row: number; column: number } | { boundary: number };

const elementOf = (node: Node) => (node instanceof Element ? node : node.parentElement);

function closestInside(content: Element, node: Node | null | undefined, selector: string): Element | null {
  const found = node ? elementOf(node)?.closest(selector) : null;
  return found && content.contains(found) ? found : null;
}

export function itemKeyAt(content: Element, node: Node | null | undefined): string | null {
  return closestInside(content, node, "[data-diff-item]")?.getAttribute("data-diff-item") ?? null;
}

export function cellSideAt(content: Element, node: Node | null | undefined): CopySide {
  const cell = closestInside(content, node, "[data-diff-cell]");
  return cell?.getAttribute("data-diff-cell") === "old" ? "old" : "new";
}

export interface SelectionPoint {
  node: Node;
  offset: number;
}

/// The outer end of the mounted line row number `row`, counted like the boundaries of the model.
export function edgePoint(
  content: Element,
  items: DiffItem[],
  row: number,
  below: boolean,
): SelectionPoint | null {
  const side = content.getAttribute("data-copy-side");
  let at = 0;
  for (const item of items) {
    if (item.kind !== "block") continue;
    for (const [i, { kind }] of item.rows.entries()) {
      if (kind === "separator" || at++ !== row) continue;
      const block = [...content.querySelectorAll("[data-diff-item]")].find(
        (el) => el.getAttribute("data-diff-item") === item.key,
      );
      const element = block?.children[i];
      const code = element?.querySelector(side ? `[data-diff-code="${side}"]` : "[data-diff-code]") ?? element;
      return code ? { node: code, offset: below ? code.childNodes.length : 0 } : null;
    }
  }
  return null;
}

/// Text of the selection, built from the model so that unmounted rows are included.
/// Null when the selection touches no code of this diff.
export function selectionText(
  content: Element,
  items: DiffItem[],
  selection: Selection,
  split: boolean,
  onScreen: () => { first: number; end: number },
): string | null {
  const range = selection.rangeCount > 0 ? selection.getRangeAt(0) : null;
  if (!range || range.collapsed || !range.intersectsNode(content)) return null;
  const side = split ? cellSideAt(content, selection.anchorNode) : null;

  const lines: (DiffLine | null)[] = [];
  const starts = new Map<string, { item: DiffItem; row: number }>();
  for (const item of items) {
    if (item.kind !== "block") continue;
    starts.set(item.key, { item, row: lines.length });
    for (const row of item.rows) {
      if (row.kind === "line") lines.push(row.line);
      else if (row.kind === "pair") lines.push(side === "old" ? row.left : row.right);
    }
  }

  function rowPosition(row: Element, node: Node, offset: number): Position {
    const itemElement = row.closest("[data-diff-item]")!;
    const { item, row: first } = starts.get(itemElement.getAttribute("data-diff-item")!)!;
    const rows = item.kind === "block" ? item.rows : [];
    const at = Array.prototype.indexOf.call(itemElement.children, row);
    const index = first + rows.slice(0, at).filter((r) => r.kind !== "separator").length;
    if (rows[at].kind === "separator") return { boundary: index };
    const code = row.querySelector(side ? `[data-diff-code="${side}"]` : "[data-diff-code]");
    if (!code) return { row: index, column: 0 };
    if (code.contains(node)) {
      const before = document.createRange();
      before.setStart(code, 0);
      before.setEnd(node, offset);
      return { row: index, column: before.toString().length };
    }
    const point = document.createRange();
    point.setStart(node, offset);
    point.collapse(true);
    return { row: index, column: point.comparePoint(code, 0) > 0 ? 0 : Infinity };
  }

  function position(node: Node, offset: number): Position | null {
    if (!content.contains(node)) return null;
    const row = closestInside(content, node, "[data-diff-row]");
    if (row) return rowPosition(row, node, offset);
    const point = document.createRange();
    point.setStart(node, offset);
    point.collapse(true);
    const next = [...content.querySelectorAll("[data-diff-row]")].find((r) => point.comparePoint(r, 0) >= 0);
    if (!next) return { boundary: lines.length };
    const at = rowPosition(next, next, 0);
    return { boundary: "boundary" in at ? at.boundary : at.row };
  }

  const start = position(range.startContainer, range.startOffset);
  const end = position(range.endContainer, range.endOffset);
  let from = start && ("boundary" in start ? { row: start.boundary, column: 0 } : start);
  let to = end && ("boundary" in end ? { row: end.boundary - 1, column: Infinity } : end);
  // One end dragged out of the list takes no more than what shows there. A selection around the
  // whole list, as Ctrl+A makes it, takes everything.
  if (from && !to) to = { row: Math.max(onScreen().end - 1, from.row), column: Infinity };
  if (to && !from) from = { row: Math.min(onScreen().first, to.row), column: 0 };
  from ??= { row: 0, column: 0 };
  to ??= { row: lines.length - 1, column: Infinity };

  const copied: string[] = [];
  for (let i = from.row; i <= to.row; i++) {
    const line = lines[i];
    if (!line) continue;
    copied.push(line.content.slice(i === from.row ? from.column : 0, i === to.row ? to.column : undefined));
  }
  return copied.length > 0 ? copied.join("\n") : null;
}
