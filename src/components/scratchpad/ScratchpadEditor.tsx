import { useEffect, useRef, useState } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { syntaxHighlighting } from "@codemirror/language";
import { currentHighlightStyle, useThemeName, popupTheme } from "@/lib/codemirrorHighlight";
import { searchKeymap } from "@codemirror/search";
import { indentWithTab } from "@codemirror/commands";
import { applyStoreText, fromStore } from "@/lib/storeText";
import { SaveNotices } from "@/components/editor/SaveNotices";
import { livePreview, markdownLinkClicks, previewMarkdown } from "@/lib/livePreview";
import { openMarkdownHref } from "@/lib/markdown/openMarkdownHref";
import { livePreviewAtom } from "@/stores/livePreview";
import {
  attachNote,
  currentScratchpadSelectionAtom,
  scratchpadCursorAtom,
  scratchpadFocusSignalAtom,
  type NoteHandle,
  type NoteViewState,
} from "@/stores/scratchpad";
import { appStore } from "@/stores/jotaiStore";
import { useCodeMirrorMentionPicker } from "@/hooks/useCodeMirrorMentionPicker";
import { openVaultWikilink } from "./obsidianWikilinkExtension";
import { registerMountedEditor } from "./mountedEditors";

const editorTheme = EditorView.theme({
  "&": {
    background: "transparent",
    color: "var(--foreground)",
    height: "100%",
  },
  ".cm-scroller": {
    fontFamily: "var(--font-sans)",
    fontSize: "13px",
    lineHeight: "1.55",
  },
  ".cm-content": {
    caretColor: "#f97316",
    padding: "10px 14px",
  },
  ".cm-cursor": { borderLeftColor: "#f97316" },
  // Match the higher-specificity focused default so the themed orange wins.
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground": {
    backgroundColor: "rgba(249, 115, 22, 0.55)",
  },
  ".cm-selectionLayer .cm-selectionBackground": {
    backgroundColor: "rgba(249, 115, 22, 0.45)",
  },
  ".cm-content ::selection": {
    backgroundColor: "rgba(249, 115, 22, 0.55)",
    color: "inherit",
  },
  ".cm-activeLine": { backgroundColor: "transparent" },
  ".cm-gutters": { display: "none" },
});

interface ScratchpadEditorProps {
  tabId: string;
}

export function ScratchpadEditor({ tabId }: ScratchpadEditorProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const handleRef = useRef<NoteHandle | null>(null);
  const [{ record, loadError, closeRefused }, setNote] = useState<NoteViewState>({
    record: null,
    loadError: null,
    closeRefused: false,
  });
  const ready = record !== null;
  const setSelection = useSetAtom(currentScratchpadSelectionAtom);
  const focusSignal = useAtomValue(scratchpadFocusSignalAtom);
  const theme = useThemeName();
  const [highlight] = useState(() => new Compartment());
  const live = useAtomValue(livePreviewAtom);
  const [mode] = useState(() => new Compartment());
  const { extension: mentionExtension, overlay: mentionOverlay } = useCodeMirrorMentionPicker();
  // Read live at view creation: the extension must not rebuild the view.
  const mentionExtRef = useRef(mentionExtension);
  mentionExtRef.current = mentionExtension;

  useEffect(() => {
    const releaseMounted = registerMountedEditor(tabId);
    let conflicted = false;
    const handle = attachNote(tabId, (state) => {
      // In the same step as the store: a key typed into an old view would pass as an edit of the new text.
      // Only `Load disk version` replaces the text of a note in conflict.
      if (state.record && viewRef.current) applyStoreText(viewRef.current, state.record.text, conflicted);
      conflicted = !!state.record?.conflict;
      setNote(state);
    });
    handleRef.current = handle;
    return () => {
      releaseMounted();
      handle.detach();
    };
  }, [tabId]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container || !ready) return;

    const updateListener = EditorView.updateListener.of((update) => {
      if (update.docChanged && !update.transactions.some((tr) => tr.annotation(fromStore))) {
        handleRef.current?.edit(update.state.doc.toString());
      }
      if (update.selectionSet || update.docChanged) {
        const sel = update.state.selection.main;
        setSelection(update.state.sliceDoc(sel.from, sel.to));
      }
    });

    const state = EditorState.create({
      doc: handleRef.current?.text() ?? "",
      extensions: [
        basicSetup,
        popupTheme,
        editorTheme,
        previewMarkdown(),
        mode.of(appStore.get(livePreviewAtom) ? livePreview() : []),
        highlight.of(syntaxHighlighting(currentHighlightStyle())),
        keymap.of([indentWithTab, ...searchKeymap]),
        mentionExtRef.current,
        markdownLinkClicks({ openHref: openMarkdownHref, openWikilink: openVaultWikilink }),
        updateListener,
        EditorView.lineWrapping,
      ],
    });

    const view = new EditorView({ state, parent: container });
    viewRef.current = view;
    const savedCursor = appStore.get(scratchpadCursorAtom)[tabId];
    const docLen = view.state.doc.length;
    const target = savedCursor !== undefined ? Math.min(savedCursor, docLen) : docLen;
    view.dispatch({
      selection: { anchor: target, head: target },
      scrollIntoView: true,
    });
    view.focus();

    return () => {
      const cursor = view.state.selection.main.head;
      appStore.set(scratchpadCursorAtom, (prev) => ({ ...prev, [tabId]: cursor }));
      view.destroy();
      viewRef.current = null;
      setSelection("");
    };
  }, [tabId, ready, highlight, mode, setSelection]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: mode.reconfigure(live ? livePreview() : []) });
  }, [live, mode]);

  useEffect(() => {
    viewRef.current?.dispatch({
      effects: highlight.reconfigure(syntaxHighlighting(currentHighlightStyle())),
    });
  }, [theme, highlight]);

  // Re-focus the editor when the panel signals it (open, restored, etc.).
  // Skips the initial render — the mount effect already focused the view.
  useEffect(() => {
    if (focusSignal === 0) return;
    const view = viewRef.current;
    if (!view) return;
    view.focus();
  }, [focusSignal]);

  // The notice unmounts with the choice, which would leave the focus on nothing.
  function choose(how: "keepMine" | "loadDisk") {
    handleRef.current?.[how]();
    viewRef.current?.focus();
  }

  const closeWithoutSaving = () => handleRef.current?.closeWithoutSaving();

  return (
    <div className="relative flex h-full flex-col">
      {record && (
        <SaveNotices
          subject="note"
          conflict={record.conflict}
          loadDiskError={record.loadDiskError}
          error={record.error}
          onKeepMine={() => choose("keepMine")}
          onLoadDisk={() => choose("loadDisk")}
          onDiscard={closeWithoutSaving}
          onCloseWithoutSaving={closeRefused ? closeWithoutSaving : undefined}
        />
      )}
      {!record && loadError !== null && (
        <div
          role="alert"
          className="border-b border-destructive/30 bg-destructive/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]"
        >
          Could not open the note: {loadError}
        </div>
      )}
      <div ref={containerRef} className="flex-1 min-h-0 overflow-auto" />
      {mentionOverlay}
    </div>
  );
}
