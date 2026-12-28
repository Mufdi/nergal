import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import type { EditorState, Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { bareUrlsIn, wikilinksIn } from "./patterns";

export interface MarkdownLinkOpeners {
  openHref: (href: string) => void;
  openWikilink: (note: string, heading?: string, block?: string) => void;
}

export const addressOf = (state: EditorState, from: number, to: number) =>
  state.sliceDoc(from, to).replace(/^<|>$/g, "").replace(/\\([!-/:-@[-`{-~])/g, "$1");

function linkAt(state: EditorState, pos: number, openers: MarkdownLinkOpeners): (() => void) | null {
  const line = state.doc.lineAt(pos);
  const tree = ensureSyntaxTree(state, line.to, 50) ?? syntaxTree(state);
  let href: string | null = null;
  let image = false;
  let code = false;
  for (const side of [-1, 1] as const) {
    for (let node: ReturnType<typeof tree.resolveInner> | null = tree.resolveInner(pos, side); node; node = node.parent) {
      const { name } = node;
      if (name === "InlineCode" || name === "FencedCode" || name === "CodeBlock") {
        code ||= node.from < pos && pos < node.to;
      } else if (name === "Image") {
        image = true;
      } else if (name === "Link" || name === "Autolink") {
        const url = node.getChild("URL");
        if (url) href ??= addressOf(state, url.from, url.to);
      }
    }
  }

  const within = ({ from, to }: { from: number; to: number }) => pos >= from && pos <= to;
  // In code only the address of a link around it counts, as in [`name`](url).
  const wikilink = code ? undefined : wikilinksIn(line.text, line.from).find(within);
  if (wikilink) return () => openers.openWikilink(wikilink.note, wikilink.heading, wikilink.block);
  if (!href && !image && !code) href = bareUrlsIn(line.text, line.from).find(within)?.url ?? null;
  if (!href) return null;
  const target = href;
  return () => openers.openHref(target);
}

export function markdownLinkClicks(openers: MarkdownLinkOpeners): Extension {
  return EditorView.domEventHandlers({
    mousedown(event, view) {
      if (!(event.ctrlKey || event.metaKey) || event.button !== 0) return false;
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
      const open = pos === null ? null : linkAt(view.state, pos, openers);
      if (!open) return false;
      event.preventDefault();
      open();
      return true;
    },
  });
}
