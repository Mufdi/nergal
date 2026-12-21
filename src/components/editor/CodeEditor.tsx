import { useEffect, useRef, useState } from "react";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { EditorView, keymap } from "@codemirror/view";
import { EditorState, type Text } from "@codemirror/state";
import { basicSetup } from "codemirror";
import { syntaxHighlighting } from "@codemirror/language";
import { currentHighlightStyle, useThemeName } from "@/lib/codemirrorHighlight";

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
import { invoke } from "@/lib/tauri";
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

interface CodeEditorProps {
  filePath: string;
  sessionId: string;
  readOnly?: boolean;
  /// 1-based line to reveal + select on open (deep-link `open-file?line=N`).
  gotoLine?: number | null;
  onDirtyChange?: (dirty: boolean) => void;
}

export function CodeEditor({ filePath, sessionId, readOnly = false, gotoLine = null, onDirtyChange }: CodeEditorProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const propsRef = useRef({ filePath, sessionId, onDirtyChange });
  propsRef.current = { filePath, sessionId, onDirtyChange };
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const theme = useThemeName();
  // Survives the destroy/recreate cycle triggered by a theme swap so the
  // user doesn't lose unsaved edits when toggling v1-light <-> v1-dark.
  // Keyed by file identity — when filePath/sessionId change we drop the
  // stash and re-read from disk.
  const docStashRef = useRef<{ key: string; doc: string } | null>(null);
  // The disk content the edits are measured against. It outlives the view
  // like the stash, so a rebuild for a theme or `gotoLine` change does not
  // turn an edited buffer clean.
  const baselineRef = useRef<{ key: string; doc: Text } | null>(null);
  // Null until the first build reports, so a stale flag left in the tab store
  // by an editor that unmounted with edits is corrected on mount.
  const dirtyRef = useRef<boolean | null>(null);

  function reportDirty(doc: Text) {
    const baseline = baselineRef.current;
    const dirty = baseline !== null && !doc.eq(baseline.doc);
    if (dirty === dirtyRef.current) return;
    dirtyRef.current = dirty;
    propsRef.current.onDirtyChange?.(dirty);
  }

  function saveFromView(v: EditorView) {
    if (readOnly) return;
    const { sessionId: sid, filePath: fp } = propsRef.current;
    const written = v.state.doc;
    const key = `${sid}::${fp}`;
    invoke<string>("write_file_content", { sessionId: sid, path: fp, content: written.toString() })
      .then(() => {
        if (baselineRef.current?.key === key) {
          baselineRef.current = { key, doc: written };
          const current = viewRef.current;
          if (current) reportDirty(current.state.doc);
        }
        setSaved(true);
        setTimeout(() => setSaved(false), 1500);
      })
      .catch((err) => {
        console.error("[CodeEditor] save failed:", err);
        setError(String(err));
      });
  }

  // The buffer and its edits die with the component, so the marker must too.
  useEffect(() => () => {
    if (dirtyRef.current) propsRef.current.onDirtyChange?.(false);
  }, []);

  // Listen for global save event (from Ctrl+S when focus is NOT in editor)
  useEffect(() => {
    function handler() {
      const view = viewRef.current;
      if (view) saveFromView(view);
    }
    document.addEventListener("nergal:save-file", handler);
    return () => document.removeEventListener("nergal:save-file", handler);
  });

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    let cancelled = false;
    const stashKey = `${sessionId}::${filePath}`;

    // Destroy any leftover EditorView in the container
    if (viewRef.current) {
      viewRef.current.destroy();
      viewRef.current = null;
    }
    container.replaceChildren();

    function buildView(content: string) {
      if (cancelled || !container) return;
      const saveKeymap = keymap.of([
        {
          key: "Mod-s",
          run: (v) => {
            saveFromView(v);
            return true;
          },
        },
      ]);

      const state = EditorState.create({
        doc: content,
        extensions: [
          saveKeymap,
          basicSetup,
          nergalTheme,
          syntaxHighlighting(currentHighlightStyle()),
          getLanguageExtension(filePath),
          keymap.of([indentWithTab, ...searchKeymap]),
          EditorView.editable.of(!readOnly),
          EditorView.theme({
            "&": { height: "100%", fontSize: "12px" },
            ".cm-scroller": { overflow: "auto" },
          }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) reportDirty(update.state.doc);
          }),
        ],
      });

      if (baselineRef.current?.key !== stashKey) {
        baselineRef.current = { key: stashKey, doc: state.doc };
      }
      const view = new EditorView({ state, parent: container });
      reportDirty(state.doc);
      viewRef.current = view;
      if (appStore.get(focusZoneAtom) === "panel") view.focus();
      if (gotoLine && gotoLine >= 1 && gotoLine <= view.state.doc.lines) {
        const pos = view.state.doc.line(gotoLine).from;
        view.dispatch({
          selection: { anchor: pos },
          effects: EditorView.scrollIntoView(pos, { y: "center" }),
        });
      }
      setLoading(false);
    }

    const stashed = docStashRef.current;
    if (stashed && stashed.key === stashKey) {
      docStashRef.current = null;
      buildView(stashed.doc);
    } else {
      docStashRef.current = null;
      invoke<string>("read_file_content", { sessionId, path: filePath })
        .then((content) => buildView(content))
        .catch((err) => {
          if (!cancelled) {
            setError(String(err));
            setLoading(false);
          }
        });
    }

    return () => {
      cancelled = true;
      if (viewRef.current) {
        docStashRef.current = {
          key: stashKey,
          doc: viewRef.current.state.doc.toString(),
        };
        viewRef.current.destroy();
        viewRef.current = null;
      }
      container.replaceChildren();
    };
  }, [filePath, sessionId, readOnly, theme, gotoLine]);

  if (error) {
    return (
      <div className="flex h-full items-center justify-center">
        <p className="text-xs text-destructive">{error}</p>
      </div>
    );
  }

  return (
    <div className="relative h-full w-full overflow-hidden">
      {loading && (
        <div className="absolute inset-0 flex items-center justify-center bg-card px-6">
          <ProgressBar className="max-w-32" />
        </div>
      )}
      {saved && (
        <div className="absolute right-2 top-2 z-10 rounded bg-green-500/20 px-2 py-0.5 text-[10px] text-green-400">
          Saved
        </div>
      )}
      <div ref={containerRef} className="h-full w-full" />
    </div>
  );
}
