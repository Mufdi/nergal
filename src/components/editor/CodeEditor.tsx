import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { atom, useAtomValue } from "jotai";
import { MarkdownModeStrip, MarkdownPreview } from "@/components/editor/MarkdownPreview";
import {
  FOCUS_FILE_VIEW_EVENT,
  fenceFrontmatter,
  isMarkdownPath,
  previewRefusal,
  setMarkdownMode,
} from "@/lib/markdownPreview";
import { TranslateButton, TranslationNotice } from "@/components/plan/TranslationControls";
import { useTranslation } from "@/hooks/useTranslation";
import { tabStateMapAtom } from "@/stores/rightPanel";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { EditorView, keymap } from "@codemirror/view";
import { remeasureOnTextScale } from "@/components/editor/textScaleMeasure";
import { Annotation, EditorState, Transaction } from "@codemirror/state";
import { basicSetup } from "codemirror";
import { syntaxHighlighting } from "@codemirror/language";
import { currentHighlightStyle, useThemeName, popupTheme } from "@/lib/codemirrorHighlight";

const nergalTheme = EditorView.theme({
  "&": {
    backgroundColor: "var(--card)",
    color: "var(--foreground)",
    height: "100%",
  },
  ".cm-scroller": { overflow: "auto" },
  ".cm-content": { caretColor: "#f97316" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "#f97316" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection": {
    backgroundColor: "rgba(249, 115, 22, 0.2)",
  },
  ".cm-activeLine": { backgroundColor: "var(--cm-active-line)" },
  ".cm-gutters": {
    backgroundColor: "var(--card)",
    color: "var(--muted-foreground)",
    borderRight: "1px solid var(--border)",
  },
  ".cm-activeLineGutter": { backgroundColor: "var(--cm-active-line-gutter)" },
  ".cm-lineNumbers .cm-gutterElement": { padding: "0 8px 0 4px" },
});
import { javascript } from "@codemirror/lang-javascript";
import { json } from "@codemirror/lang-json";
import { markdown } from "@codemirror/lang-markdown";
import { css } from "@codemirror/lang-css";
import { html } from "@codemirror/lang-html";
import { rust } from "@codemirror/lang-rust";
import { searchKeymap } from "@codemirror/search";
import { indentWithTab } from "@codemirror/commands";
import { attachFile, type FileHandle, type FileViewState } from "@/stores/fileAutosave";
import { ProgressBar } from "@/components/ui/ProgressBar";

function getLanguageExtension(filePath: string) {
  const ext = filePath.split(".").pop()?.toLowerCase() ?? "";
  switch (ext) {
    case "ts":
    case "tsx":
      return javascript({ typescript: true, jsx: ext === "tsx" });
    case "js":
    case "jsx":
      return javascript({ jsx: ext === "jsx" });
    case "json":
      return json();
    case "md":
    case "markdown":
    case "mdx":
      return markdown();
    case "css":
    case "scss":
      return css();
    case "html":
    case "htm":
      return html();
    case "rs":
      return rust();
    default:
      return [];
  }
}

const fromStore = Annotation.define<boolean>();

function applyStoreText(view: EditorView, text: string) {
  const current = view.state.doc.toString();
  if (current === text) return;
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  const column = head - line.from;
  const scrollTop = view.scrollDOM.scrollTop;
  const shortest = Math.min(current.length, text.length);
  let start = 0;
  while (start < shortest && current[start] === text[start]) start += 1;
  let end = 0;
  while (end < shortest - start && current[current.length - 1 - end] === text[text.length - 1 - end]) end += 1;
  view.dispatch({
    changes: { from: start, to: current.length - end, insert: text.slice(start, text.length - end) },
    annotations: [fromStore.of(true), Transaction.addToHistory.of(false)],
  });
  const target = view.state.doc.line(Math.min(line.number, view.state.doc.lines));
  view.dispatch({ selection: { anchor: Math.min(target.from + column, target.to) } });
  view.scrollDOM.scrollTop = scrollTop;
}

const noticeButton =
  "rounded border border-current/40 px-1.5 py-0.5 hover:bg-current/10 focus:outline-none focus:ring-1 focus:ring-inset focus:ring-current";

interface CodeEditorProps {
  owner: string;
  tabId: string;
  filePath: string;
  sessionId: string;
  readOnly?: boolean;
  /// 1-based line to reveal + select on open (deep-link `open-file?line=N`).
  gotoLine?: number | null;
}

export function CodeEditor({ owner, tabId, filePath, sessionId, readOnly = false, gotoLine = null }: CodeEditorProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const handleRef = useRef<FileHandle | null>(null);
  const [{ record, loadError }, setFile] = useState<FileViewState>({ record: null, loadError: null });
  const [saved, setSaved] = useState(false);
  const theme = useThemeName();
  const ready = record !== null;
  const previewRef = useRef<HTMLDivElement>(null);
  const isMarkdown = isMarkdownPath(filePath);
  const previewAtom = useMemo(
    () => atom((get) => get(tabStateMapAtom)[owner]?.tabs.find((t) => t.id === tabId)?.data?.subTab === "preview"),
    [owner, tabId],
  );
  const preview = useAtomValue(previewAtom) && isMarkdown;
  const previewText = preview ? record?.text : undefined;
  const translatable = useMemo(
    () => (previewText === undefined || previewRefusal(previewText) ? null : fenceFrontmatter(previewText)),
    [previewText],
  );
  const docId = `file:${sessionId}:${filePath}`;
  const translationView = useTranslation({
    docId,
    loaded: translatable === null ? null : { docId, text: translatable },
    sessionId,
    fallbackRef: previewRef,
  });

  function focusShownView() {
    if (previewRef.current) previewRef.current.focus();
    else viewRef.current?.focus();
  }

  // `invisible` does not take the focus away, and typed keys would still reach the file.
  useLayoutEffect(() => {
    const focused = document.activeElement;
    if (preview && focused instanceof HTMLElement && containerRef.current?.contains(focused)) focused.blur();
  }, [preview]);

  useEffect(() => {
    document.addEventListener(FOCUS_FILE_VIEW_EVENT, focusShownView);
    return () => document.removeEventListener(FOCUS_FILE_VIEW_EVENT, focusShownView);
  });

  function saveNow() {
    if (readOnly) return;
    void handleRef.current?.save().then((done) => {
      if (!done) return;
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
    });
  }

  // The text lives in the store, so a view rebuilt for a theme or `gotoLine` change loses nothing.
  useEffect(() => {
    const handle = attachFile({ owner, tabId, sessionId, path: filePath }, (state) => {
      if (state.record && viewRef.current) applyStoreText(viewRef.current, state.record.text);
      setFile(state);
    });
    handleRef.current = handle;
    return () => handle.detach();
  }, [owner, tabId, sessionId, filePath]);

  // Listen for global save event (from Ctrl+S when focus is NOT in editor)
  useEffect(() => {
    document.addEventListener("nergal:save-file", saveNow);
    return () => document.removeEventListener("nergal:save-file", saveNow);
  });

  useEffect(() => {
    const container = containerRef.current;
    if (!container || !ready) return;
    container.replaceChildren();

    const saveKeymap = keymap.of([
      {
        key: "Mod-s",
        run: () => {
          saveNow();
          return true;
        },
      },
    ]);
    const state = EditorState.create({
      doc: handleRef.current?.text() ?? "",
      extensions: [
        saveKeymap,
        basicSetup,
        popupTheme,
        nergalTheme,
        syntaxHighlighting(currentHighlightStyle()),
        getLanguageExtension(filePath),
        keymap.of([indentWithTab, ...searchKeymap]),
        EditorView.editable.of(!readOnly),
        remeasureOnTextScale,
        EditorView.theme({
          "&": { height: "100%", fontSize: "calc(12px * var(--panel-text-scale, 1))" },
          ".cm-scroller": { overflow: "auto" },
        }),
        EditorView.updateListener.of((update) => {
          if (!update.docChanged || update.transactions.some((tr) => tr.annotation(fromStore))) return;
          handleRef.current?.edit(update.state.doc.toString());
        }),
      ],
    });

    const view = new EditorView({ state, parent: container });
    viewRef.current = view;
    if (appStore.get(focusZoneAtom) === "panel") focusShownView();
    if (gotoLine && gotoLine >= 1 && gotoLine <= view.state.doc.lines) {
      const pos = view.state.doc.line(gotoLine).from;
      view.dispatch({
        selection: { anchor: pos },
        effects: EditorView.scrollIntoView(pos, { y: "center" }),
      });
    }

    return () => {
      view.destroy();
      viewRef.current = null;
      container.replaceChildren();
    };
  }, [ready, filePath, readOnly, theme, gotoLine]);

  // The notice unmounts with the conflict, which would leave the focus on nothing.
  function resolveConflict(how: "keepMine" | "loadDisk") {
    void handleRef.current?.[how]();
    focusShownView();
  }

  if (loadError) {
    return (
      <div className="flex h-full items-center justify-center">
        <p className="text-xs text-destructive">{loadError}</p>
      </div>
    );
  }

  return (
    <div className="relative flex h-full w-full flex-col overflow-hidden">
      {!ready && (
        <div className="absolute inset-0 flex items-center justify-center bg-card px-6">
          <ProgressBar className="max-w-32" />
        </div>
      )}
      {saved && (
        <div className="absolute right-2 top-2 z-10 rounded bg-green-500/20 px-2 py-0.5 text-[10px] text-green-400">
          Saved
        </div>
      )}
      {isMarkdown && (
        <MarkdownModeStrip active={preview ? "preview" : "source"} onSelect={(mode) => setMarkdownMode(tabId, mode)}>
          <TranslateButton view={translationView} />
        </MarkdownModeStrip>
      )}
      <TranslationNotice view={translationView} />
      {record?.conflict && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 border-b border-yellow-500/30 bg-yellow-500/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]"
        >
          <span>
            {record.conflict.kind === "changed"
              ? "This file changed on disk. Autosave is paused."
              : "This file was deleted. Autosave is paused."}
          </span>
          <span className="flex gap-1">
            <button type="button" className={noticeButton} onClick={() => resolveConflict("keepMine")}>
              Keep mine
            </button>
            {record.conflict.kind === "changed" && (
              <button type="button" className={noticeButton} onClick={() => resolveConflict("loadDisk")}>
                Load disk version
              </button>
            )}
          </span>
        </div>
      )}
      {record?.loadDiskError && (
        <div role="alert" className="border-b border-destructive/30 bg-destructive/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]">
          Could not load the disk version: {record.loadDiskError}
        </div>
      )}
      {record?.error && (
        <div role="alert" className="border-b border-destructive/30 bg-destructive/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]">
          Not saved: {record.error}
        </div>
      )}
      <div className="relative min-h-0 w-full flex-1">
        {/* Hidden, not unmounted or `display: none`: undo, cursor and scroll have to survive the preview. */}
        <div ref={containerRef} className={preview ? "invisible absolute inset-0" : "absolute inset-0"} />
        {preview && record && (
          <MarkdownPreview ref={previewRef} text={record.text} translation={translationView.translation} />
        )}
      </div>
    </div>
  );
}
