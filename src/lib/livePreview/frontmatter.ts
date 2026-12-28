import type { EditorState, Extension, Range } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { FRONTMATTER_PATTERN } from "@/lib/markdown/frontmatter";

// A block longer than this is not looked for: the pattern runs again after each change.
const SEARCH_LIMIT = 65_536;

/// Where the frontmatter block ends, 0 without one.
export function frontmatterEnd(state: EditorState): number {
  return FRONTMATTER_PATTERN.exec(state.sliceDoc(0, SEARCH_LIMIT))?.[0].length ?? 0;
}

const line = Decoration.line({ class: "cm-lp-frontmatter" });

function decorate(state: EditorState): DecorationSet {
  const end = frontmatterEnd(state);
  const ranges: Range<Decoration>[] = [];
  for (let pos = 0; pos < end; pos = state.doc.lineAt(pos).to + 1) ranges.push(line.range(pos));
  return Decoration.set(ranges);
}

// The parser reads the closing fence as a setext underline, so the highlighter paints a heading.
const theme = EditorView.theme({
  ".cm-lp-frontmatter, .cm-lp-frontmatter *": {
    color: "var(--secondary-foreground, currentColor)",
    fontWeight: "normal",
    fontStyle: "normal",
    textDecoration: "none",
  },
});

export const frontmatterSource: Extension = [
  ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;

      constructor(view: EditorView) {
        this.decorations = decorate(view.state);
      }

      update(update: ViewUpdate) {
        if (update.docChanged) this.decorations = decorate(update.state);
      }
    },
    { decorations: (plugin) => plugin.decorations },
  ),
  theme,
];
