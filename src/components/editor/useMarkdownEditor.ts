import { useEffect, useRef, useState, type RefObject } from "react";
import { useAtomValue } from "jotai";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { syntaxHighlighting } from "@codemirror/language";
import { searchKeymap } from "@codemirror/search";
import { indentWithTab } from "@codemirror/commands";
import { currentHighlightStyle, useThemeName, popupTheme } from "@/lib/codemirrorHighlight";
import { applyStoreText, fromStore } from "@/lib/storeText";
import type { TextRecord } from "@/lib/fileAutosaveRules";
import { livePreview, markdownLinkClicks, previewMarkdown, type LivePreviewOptions } from "@/lib/livePreview";
import { openMarkdownHref } from "@/lib/markdown/openMarkdownHref";
import { openVaultWikilink } from "@/components/scratchpad/obsidianWikilinkExtension";
import { livePreviewAtom } from "@/stores/livePreview";
import { appStore } from "@/stores/jotaiStore";

const themes = new Map<string, Extension>();

function editorTheme(fontSize: string): Extension {
  let theme = themes.get(fontSize);
  if (theme) return theme;
  theme = EditorView.theme({
    "&": {
      background: "transparent",
      color: "var(--foreground)",
      height: "100%",
    },
    ".cm-scroller": {
      fontFamily: "var(--font-sans)",
      fontSize,
      lineHeight: "1.55",
    },
    ".cm-content": {
      caretColor: "#f97316",
      padding: "10px 14px",
    },
    ".cm-cursor": { borderLeftColor: "#f97316" },
    // Match the higher-specificity focused default so the themed orange wins.
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground": {
      backgroundColor: "rgba(249, 115, 22, 0.2)",
    },
    ".cm-selectionLayer .cm-selectionBackground": {
      backgroundColor: "rgba(249, 115, 22, 0.2)",
    },
    ".cm-content ::selection": {
      backgroundColor: "rgba(249, 115, 22, 0.2)",
      color: "inherit",
    },
    ".cm-activeLine": { backgroundColor: "transparent" },
    ".cm-gutters": { display: "none" },
  });
  themes.set(fontSize, theme);
  return theme;
}

/// The attach listener of a view: shows each text of the store in the editor. It must run in the
/// same step as the store, or a key typed into an old view would pass as an edit of the new text.
export function storeTextFollower(viewRef: RefObject<EditorView | null>): (record: TextRecord | null) => void {
  let conflicted = false;
  return (record) => {
    // Only `Load disk version` replaces the text of a note in conflict.
    if (record && viewRef.current) applyStoreText(viewRef.current, record.text, conflicted);
    conflicted = !!record?.conflict;
  };
}

export interface MarkdownEditorOptions {
  viewRef: RefObject<EditorView | null>;
  /// The view is rebuilt when it changes.
  docKey: string;
  ready: boolean;
  handleRef: RefObject<{ text: () => string; edit: (text: string) => void } | null>;
  fontSize: string;
  preview?: LivePreviewOptions;
  /// Read at view creation: a new value does not rebuild the view.
  extensions?: Extension;
  initialCursor?: () => number | undefined;
  onCreate?: (view: EditorView) => void;
  onClose?: (cursor: number) => void;
  onSelection?: (text: string) => void;
}

/// Returns the ref of the element that holds the editor.
export function useMarkdownEditor(options: MarkdownEditorOptions): RefObject<HTMLDivElement | null> {
  const { viewRef, docKey, ready } = options;
  const containerRef = useRef<HTMLDivElement | null>(null);
  const latest = useRef(options);
  latest.current = options;
  const live = useAtomValue(livePreviewAtom);
  const theme = useThemeName();
  const [highlight] = useState(() => new Compartment());
  const [mode] = useState(() => new Compartment());

  useEffect(() => {
    const container = containerRef.current;
    if (!container || !ready) return;
    const { handleRef, fontSize, preview, extensions, initialCursor, onCreate } = latest.current;

    const updateListener = EditorView.updateListener.of((update) => {
      if (update.docChanged && !update.transactions.some((tr) => tr.annotation(fromStore))) {
        handleRef.current?.edit(update.state.doc.toString());
      }
      if (update.selectionSet || update.docChanged) {
        const sel = update.state.selection.main;
        latest.current.onSelection?.(update.state.sliceDoc(sel.from, sel.to));
      }
    });

    const state = EditorState.create({
      doc: handleRef.current?.text() ?? "",
      extensions: [
        basicSetup,
        popupTheme,
        editorTheme(fontSize),
        previewMarkdown(),
        mode.of(appStore.get(livePreviewAtom) ? livePreview(preview) : []),
        highlight.of(syntaxHighlighting(currentHighlightStyle())),
        keymap.of([indentWithTab, ...searchKeymap]),
        extensions ?? [],
        markdownLinkClicks({ openHref: openMarkdownHref, openWikilink: openVaultWikilink }),
        updateListener,
        EditorView.lineWrapping,
      ],
    });

    const view = new EditorView({ state, parent: container });
    viewRef.current = view;
    const docLen = view.state.doc.length;
    const target = Math.min(initialCursor?.() ?? docLen, docLen);
    view.dispatch({
      selection: { anchor: target, head: target },
      scrollIntoView: true,
    });
    onCreate?.(view);

    return () => {
      latest.current.onClose?.(view.state.selection.main.head);
      view.destroy();
      viewRef.current = null;
      latest.current.onSelection?.("");
    };
  }, [docKey, ready, highlight, mode, viewRef]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: mode.reconfigure(live ? livePreview(latest.current.preview) : []) });
  }, [live, mode, viewRef]);

  useEffect(() => {
    viewRef.current?.dispatch({
      effects: highlight.reconfigure(syntaxHighlighting(currentHighlightStyle())),
    });
  }, [theme, highlight, viewRef]);

  return containerRef;
}
