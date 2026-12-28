import type { Nodes, Root } from "mdast";

export const SOURCE_LINE_ATTR = "data-source-line";

const BLOCKS = new Set(["paragraph", "heading", "listItem", "code", "table", "blockquote"]);

/// Lets a rendered block be traced back to its line, so the editor can open where the reader was.
export function remarkSourceLines() {
  const mark = (node: Nodes) => {
    if (BLOCKS.has(node.type) && node.position) {
      const data = node.data as { hProperties?: Record<string, unknown> } | undefined;
      node.data = {
        ...data,
        hProperties: { ...data?.hProperties, [SOURCE_LINE_ATTR]: node.position.start.line },
      } as Nodes["data"];
    }
    if ("children" in node) for (const child of node.children) mark(child as Nodes);
  };
  return (tree: Root) => mark(tree);
}

/// The line of the first block still on screen in `scroller`, 1 when none can be told.
export function firstVisibleLine(scroller: Element | null): number {
  if (!scroller) return 1;
  const { top } = scroller.getBoundingClientRect();
  for (const block of scroller.querySelectorAll(`[${SOURCE_LINE_ATTR}]`)) {
    if (block.getBoundingClientRect().bottom > top) return Number(block.getAttribute(SOURCE_LINE_ATTR));
  }
  return 1;
}

/// Offset of a line in an editor, where every line break counts as one character.
export function lineOffset(text: string, line: number): number {
  return text
    .split(/\r\n|\r|\n/)
    .slice(0, line - 1)
    .reduce((sum, each) => sum + each.length + 1, 0);
}
