import { syntaxTree } from "@codemirror/language";
import { EditorSelection, type Extension, Facet, type Range, StateEffect } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, WidgetType } from "@codemirror/view";
import { frontmatterEnd } from "./frontmatter";
import { addressOf } from "./linkClicks";
import { bareUrlsIn, wikilinksIn } from "./patterns";
import { previewTheme } from "./theme";

class MarkerWidget extends WidgetType {
  constructor(
    readonly kind: "bullet" | "task" | "hr",
    readonly checked = false,
  ) {
    super();
  }

  eq(other: MarkerWidget) {
    return other.kind === this.kind && other.checked === this.checked;
  }

  toDOM() {
    const el = document.createElement("span");
    el.className = `cm-lp-${this.kind}`;
    if (this.kind === "bullet") el.textContent = "•";
    if (this.kind === "task") {
      el.dataset.checked = String(this.checked);
      el.setAttribute("role", "img");
      el.setAttribute("aria-label", this.checked ? "Done task" : "Open task");
    }
    return el;
  }

  // Otherwise a press on the widget would not place the cursor on its line.
  ignoreEvent() {
    return false;
  }
}

const INLINE_STYLES: Record<string, [mark: string, style: string]> = {
  StrongEmphasis: ["EmphasisMark", "strong"],
  Emphasis: ["EmphasisMark", "em"],
  Strikethrough: ["StrikethroughMark", "strike"],
  InlineCode: ["CodeMark", "code"],
};

const skipsFrontmatter = Facet.define<boolean, boolean>({ combine: (values) => values.includes(true) });

const linkMark = (address: string) =>
  Decoration.mark({ class: "cm-lp-link", attributes: { title: `${address}\nCtrl+click to open` } });

function decorate(view: EditorView, selection: EditorSelection): DecorationSet {
  const { state } = view;
  const { doc } = state;
  const ranges: Range<Decoration>[] = [];
  const tree = syntaxTree(state);
  const seenNodes = new Set<string>();
  const seenLinks = new Set<number>();
  const sourceEnd = state.facet(skipsFrontmatter) ? frontmatterEnd(state) : 0;

  const touched = (from: number, to: number) => {
    const start = doc.lineAt(from).from;
    const end = doc.lineAt(to).to;
    return selection.ranges.some((range) => range.from <= end && range.to >= start);
  };
  // A view plugin may not replace a line break.
  const hide = (from: number, to: number, widget?: WidgetType) => {
    if (from >= to || to > doc.lineAt(from).to || touched(from, to)) return;
    ranges.push(Decoration.replace({ widget, isHiddenSymbol: !widget }).range(from, to));
  };
  const mark = (from: number, to: number, decoration: Decoration) => {
    if (from < to) ranges.push(decoration.range(from, to));
  };
  const spaceAfter = (pos: number) => (/[ \t]/.test(doc.sliceString(pos, pos + 1)) ? 1 : 0);

  for (const visible of view.visibleRanges) {
    const lineClass = (from: number, to: number, name: string) => {
      const end = Math.min(to, visible.to);
      for (let pos = Math.max(from, visible.from); pos <= end; ) {
        const line = doc.lineAt(pos);
        const key = `${name}@${line.from}`;
        if (!seenNodes.has(key)) {
          seenNodes.add(key);
          ranges.push(Decoration.line({ class: `cm-lp-${name}` }).range(line.from));
        }
        pos = line.to + 1;
      }
    };

    const wikilinks: ReturnType<typeof wikilinksIn> = [];
    const urls: ReturnType<typeof bareUrlsIn> = [];
    for (let pos = visible.from; pos <= visible.to; ) {
      const line = doc.lineAt(pos);
      pos = line.to + 1;
      // One huge line can hold thousands of links outside the visible part.
      const shown = (link: { from: number; to: number }) => {
        if (link.from < sourceEnd) return false;
        if (link.to < visible.from || link.from > visible.to || seenLinks.has(link.from)) return false;
        seenLinks.add(link.from);
        return true;
      };
      // `![[x]]` embeds another note, which the preview does not render.
      wikilinks.push(...wikilinksIn(line.text, line.from).filter((w) => line.text[w.from - line.from - 1] !== "!" && shown(w)));
      urls.push(...bareUrlsIn(line.text, line.from).filter(shown));
    }

    const dropCovered = (from: number, to: number) => {
      for (const candidates of [wikilinks, urls]) {
        for (let i = candidates.length - 1; i >= 0; i--) {
          if (from <= candidates[i].from && to > candidates[i].from) candidates.splice(i, 1);
        }
      }
    };
    const insideCandidate = (from: number, to: number) =>
      wikilinks.some((w) => from >= w.from && to <= w.to) || urls.some((u) => from >= u.from && to <= u.to);

    tree.iterate({
      from: visible.from,
      to: visible.to,
      enter: (ref) => {
        const { name, from, to } = ref;
        if (name === "Document") return;
        // A node that reaches past the block still has children to decorate after it.
        if (from < sourceEnd) return to <= sourceEnd ? false : undefined;
        if (name === "InlineCode" || name === "FencedCode" || name === "CodeBlock" || /^(HTML|Comment)/.test(name)) {
          dropCovered(from, to);
        }
        // A wikilink or a bare address is plain text, whatever markdown reads inside it.
        if (insideCandidate(from, to)) return false;
        const key = `${name}:${from}`;
        const first = !seenNodes.has(key);
        seenNodes.add(key);
        const node = ref.node;

        const heading = /^(ATX|Setext)Heading(\d)$/.exec(name);
        if (heading?.[1] === "ATX") {
          lineClass(from, to, `h${heading[2]}`);
          if (!first) return;
          for (const header of node.getChildren("HeaderMark")) {
            if (header.from === from) {
              const spaces = /^[ \t]*/.exec(doc.sliceString(header.to, doc.lineAt(header.to).to))![0];
              hide(header.from, header.to + spaces.length);
            } else {
              const before = doc.sliceString(from, header.from);
              hide(from + before.trimEnd().length, header.to);
            }
          }
        } else if (heading) {
          const underline = node.getChild("HeaderMark");
          // While its line has the cursor, an underline may be the start of a list.
          if (!underline || touched(underline.from, underline.to)) return;
          lineClass(from, doc.lineAt(underline.from).from - 1, `h${heading[2]}`);
          if (first) hide(underline.from, underline.to);
        } else if (name === "FencedCode") {
          lineClass(from, to, "codeblock");
        } else if (name === "Blockquote") {
          lineClass(from, to, "quote");
        } else if (name === "CodeMark" && node.parent?.name === "FencedCode") {
          if (first) hide(from, to);
        } else if (name === "QuoteMark") {
          if (first) hide(from, to + spaceAfter(to));
        } else if (name === "ListMark") {
          if (!first || !/^[-+*]$/.test(doc.sliceString(from, to))) return;
          if (node.parent?.getChild("Task")) hide(from, to + spaceAfter(to));
          else hide(from, to, new MarkerWidget("bullet"));
        } else if (name === "TaskMarker") {
          if (first) hide(from, to, new MarkerWidget("task", /x/i.test(doc.sliceString(from, to))));
        } else if (name === "HorizontalRule") {
          if (first) hide(from, to, new MarkerWidget("hr"));
        } else if (first && name in INLINE_STYLES) {
          const [markName, style] = INLINE_STYLES[name];
          const marks = node.getChildren(markName);
          if (marks.length < 2) return;
          const open = marks[0];
          const close = marks[marks.length - 1];
          mark(open.to, close.from, Decoration.mark({ class: `cm-lp-${style}` }));
          hide(open.from, open.to);
          hide(close.from, close.to);
        } else if (name === "Link" || name === "Image" || name === "Autolink") {
          const url = node.getChild("URL");
          // Without an address it is plain brackets, and across lines it cannot be replaced.
          if (!url) return;
          dropCovered(from, to);
          if (!first || doc.lineAt(from).to < to) return;
          const [open, close] = node.getChildren("LinkMark");
          if (!open || !close) return;
          const textFrom = open.to;
          const textTo = close.from;
          if (textFrom >= textTo) return;
          if (name !== "Image") mark(textFrom, textTo, linkMark(addressOf(state, url.from, url.to)));
          hide(from, textFrom);
          hide(textTo, to);
        }
      },
    });

    for (const { from, to, labelFrom, note, heading, block, alias } of wikilinks) {
      const anchor = heading ? `#${heading}` : block ? `^${block}` : "";
      const labelTo = to - 2;
      mark(labelFrom, labelTo, linkMark(alias === undefined ? doc.sliceString(from + 2, labelTo) : `${note}${anchor}`));
      hide(from, labelFrom);
      hide(labelTo, to);
    }
    for (const { from, to, url } of urls) mark(from, to, linkMark(url));
  }

  return Decoration.set(ranges, true);
}

const released = StateEffect.define<null>();

// The pointer lands behind a hidden symbol, so a drag over a whole line would leave its symbols out.
function withHiddenEdges({ state }: EditorView, decorations: DecorationSet): EditorSelection {
  const hiddenBetween = (from: number, to: number) => {
    let reached = from;
    decorations.between(from, to, (start, end, { spec }) => {
      if (end > start && spec.isHiddenSymbol && start <= reached) reached = Math.max(reached, end);
    });
    return reached >= to;
  };
  return EditorSelection.create(
    state.selection.ranges.map((range) => {
      if (range.empty) return range;
      const first = state.doc.lineAt(range.from).from;
      const last = state.doc.lineAt(range.to).to;
      const from = hiddenBetween(first, range.from) ? first : range.from;
      const to = hiddenBetween(range.to, last) ? last : range.to;
      return range.head < range.anchor ? EditorSelection.range(to, from) : EditorSelection.range(from, to);
    }),
    state.selection.mainIndex,
  );
}

const livePreviewPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    // The selection from before a mouse press. Symbols that showed up under a held button would
    // move the text and turn the press into a drag.
    private held: EditorSelection | null = null;
    private stopListening: (() => void) | null = null;

    constructor(readonly view: EditorView) {
      this.decorations = decorate(view, view.state.selection);
    }

    update(update: ViewUpdate) {
      if (this.held && update.docChanged) this.held = this.held.map(update.changes);
      if (
        update.docChanged ||
        update.selectionSet ||
        update.viewportChanged ||
        syntaxTree(update.startState) !== syntaxTree(update.state) ||
        update.transactions.some((tr) => tr.effects.some((effect) => effect.is(released)))
      ) {
        this.decorations = decorate(update.view, this.held ?? update.state.selection);
      }
    }

    press(isSingle: boolean) {
      if (this.held) return;
      this.held = this.view.state.selection;
      const win = this.view.dom.ownerDocument.defaultView!;
      const release = () => {
        this.stopListening?.();
        this.held = null;
        this.view.dispatch({
          effects: released.of(null),
          selection: isSingle ? withHiddenEdges(this.view, this.decorations) : undefined,
        });
      };
      const move = (event: MouseEvent) => {
        if (event.buttons === 0) release();
      };
      // On the window, so CodeMirror's own handlers on the document read the pointer before the text moves.
      win.addEventListener("mouseup", release);
      win.addEventListener("mousemove", move);
      win.addEventListener("keydown", release, true);
      this.stopListening = () => {
        win.removeEventListener("mouseup", release);
        win.removeEventListener("mousemove", move);
        win.removeEventListener("keydown", release, true);
        this.stopListening = null;
      };
    }

    destroy() {
      this.stopListening?.();
    }
  },
  {
    decorations: (plugin) => plugin.decorations,
    eventHandlers: {
      mousedown(event) {
        if (event.button === 0) this.press(event.detail === 1);
      },
    },
  },
);

export interface LivePreviewOptions {
  /// Shows a frontmatter block at the start as source.
  frontmatter?: boolean;
}

export function livePreview({ frontmatter = false }: LivePreviewOptions = {}): Extension {
  return [livePreviewPlugin, previewTheme, skipsFrontmatter.of(frontmatter)];
}
