import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Compartment } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { SaveNotices } from "@/components/editor/SaveNotices";
import { remeasureOnTextScale } from "@/components/editor/textScaleMeasure";
import { storeTextFollower, useMarkdownEditor } from "@/components/editor/useMarkdownEditor";
import { NATIVE_TAB_ATTR } from "@/hooks/tabRoute";
import { frontmatterSource } from "@/lib/livePreview";
import { firstVisibleLine, lineOffset } from "@/lib/markdown/sourceLines";
import { focusIfPanelZone } from "@/lib/panelFocus";
import type { DocHandle, DocViewState } from "@/stores/savedDocs";

/// For a view that closed by itself. Not a click target, so it is focusable only while focused.
function focusBody(element: HTMLElement | null): void {
  if (!element) return;
  element.tabIndex = -1;
  focusIfPanelZone(element);
  if (document.activeElement !== element) element.removeAttribute("tabindex");
  else element.addEventListener("blur", () => element.removeAttribute("tabindex"), { once: true });
}

export interface SavedDocViewProps {
  docKey: string;
  attach: (listener: (state: DocViewState) => void) => DocHandle;
  /// The user asks for the editor. It shows once there is a text that may be edited.
  editing: boolean;
  /// Why the loaded text cannot be edited, `null` when it can.
  readOnlyReason: (state: DocViewState) => string | null;
  /// A finished read found that the editor cannot stay open.
  onEditorRefused: () => void;
  /// Bumped by each view switch of the user, which moves the focus to the shown view.
  switched: number;
  header?: (state: DocViewState) => ReactNode;
  onState?: (state: DocViewState) => void;
  subject: "note" | "file";
  goneView: ReactNode;
  failedView: (error: string) => ReactNode;
  loadingView: ReactNode;
  /// Keeps the shown text still while the view works on its elements.
  paused?: boolean;
  /// The reading view.
  children: (text: string) => ReactNode;
  /// Called while the editor is on screen. The answer is called once it is not.
  holdWhileEditing?: () => (saved: Promise<unknown>) => void;
}

export function SavedDocView({
  docKey,
  attach,
  editing,
  readOnlyReason,
  onEditorRefused,
  switched,
  header,
  onState,
  subject,
  goneView,
  failedView,
  loadingView,
  paused = false,
  children,
  holdWhileEditing,
}: SavedDocViewProps) {
  const viewRef = useRef<EditorView | null>(null);
  const handleRef = useRef<DocHandle | null>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const readingRef = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<DocViewState>({ record: null, loadError: null, gone: false });
  const { record, loadError, gone } = state;
  const reason = readOnlyReason(state);
  const showEditor = editing && record !== null && reason === null;
  const finishedRead = record !== null || loadError !== null || gone;

  const startLine = useRef(1);
  const readingTop = useRef(0);

  // Kept once used, so undo, cursor and scroll survive the reading view.
  const [used, setUsed] = useState(false);
  if (showEditor && !used) {
    // Read during render: the commit removes the reading view.
    startLine.current = firstVisibleLine(readingRef.current);
    setUsed(true);
  }

  useEffect(() => {
    const follow = storeTextFollower(viewRef);
    let shown: string | null = null;
    const handle = attach((next) => {
      follow(next.record);
      const text = next.record?.text ?? null;
      const reading = readingRef.current;
      // What replaces a focused link would drop the focus out of the panel.
      if ((text !== shown || next.gone) && reading?.contains(document.activeElement)) focusIfPanelZone(reading);
      shown = text;
      setState(next);
      onState?.(next);
    });
    handleRef.current = handle;
    return () => handle.detach();
  }, [docKey]);

  const save = () => void handleRef.current?.save();
  const [editable] = useState(() => new Compartment());
  const [extensions] = useState(() => [
    editable.of([]),
    frontmatterSource,
    remeasureOnTextScale,
    keymap.of([
      {
        key: "Mod-s",
        run: () => {
          save();
          return true;
        },
      },
    ]),
  ]);

  // After the attach effect, so a new view reads the text of the attached document.
  const containerRef = useMarkdownEditor({
    viewRef,
    docKey,
    ready: used && record !== null,
    handleRef,
    fontSize: "calc(13px * var(--panel-text-scale, 1))",
    preview: { frontmatter: true },
    extensions,
    initialCursor: () => lineOffset(handleRef.current?.text() ?? "", startLine.current),
    onCreate: (view) =>
      view.dispatch({ effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: "start" }) }),
  });

  useLayoutEffect(() => {
    if (!showEditor && readingRef.current) readingRef.current.scrollTop = readingTop.current;
  }, [showEditor]);

  const noticeRef = useRef<HTMLDivElement>(null);
  const noticeShown = !!(record?.conflict || record?.loadDiskError || record?.error);
  const shifted = useRef(0);
  // A notice pushes the editor down: scrolling by its height keeps the text still under the eyes.
  useLayoutEffect(() => {
    const view = viewRef.current;
    if (!view || !showEditor) return;
    if (!noticeShown) {
      view.scrollDOM.scrollTop -= shifted.current;
      shifted.current = 0;
      return;
    }
    const height = noticeRef.current?.offsetHeight ?? 0;
    if (height === 0 || shifted.current !== 0) return;
    const caret = view.coordsAtPos(view.state.selection.main.head);
    // Scrolling would take a caret on the first lines off screen.
    if (caret && caret.top - view.scrollDOM.getBoundingClientRect().top < height) return;
    const before = view.scrollDOM.scrollTop;
    view.scrollDOM.scrollTop = before + height;
    shifted.current = view.scrollDOM.scrollTop - before;
  }, [noticeShown, showEditor]);

  useEffect(() => {
    document.addEventListener("nergal:save-file", save);
    return () => document.removeEventListener("nergal:save-file", save);
  }, []);

  useEffect(() => {
    if (editing && finishedRead && reason !== null) onEditorRefused();
  }, [editing, finishedRead, reason, onEditorRefused]);

  useEffect(() => {
    handleRef.current?.setPaused(paused);
  }, [paused]);

  // No key may reach an editor that is not on screen. Moving the focus is not enough: WebKit types
  // at its last selection, which stays inside an editable element.
  useLayoutEffect(() => {
    viewRef.current?.dispatch({ effects: editable.reconfigure(EditorView.editable.of(showEditor)) });
    const focused = document.activeElement;
    if (showEditor || !(focused instanceof HTMLElement) || !containerRef.current?.contains(focused)) return;
    focused.blur();
    focusBody(bodyRef.current);
  }, [showEditor, containerRef, editable]);

  // A switch waits here until its view exists: the editor needs the text first.
  const handled = useRef(switched);
  useEffect(() => {
    if (switched === handled.current) return;
    if (editing && !showEditor) return;
    handled.current = switched;
    focusIfPanelZone(showEditor ? viewRef.current : readingRef.current);
  }, [switched, editing, showEditor]);

  useEffect(() => {
    if (!showEditor || !holdWhileEditing) return;
    const release = holdWhileEditing();
    return () => release(handleRef.current?.save() ?? Promise.resolve());
  }, [showEditor]);

  // The notice unmounts with the choice, which would leave the focus on nothing.
  function choose(how: "keepMine" | "loadDisk") {
    handleRef.current?.[how]();
    focusIfPanelZone(showEditor ? viewRef.current : readingRef.current);
  }

  function discard() {
    handleRef.current?.discard();
    focusBody(bodyRef.current);
  }

  return (
    <>
      {header?.(state)}
      <div ref={bodyRef} data-saved-doc className="flex min-h-0 flex-1 flex-col outline-none">
        <div ref={noticeRef} className="shrink-0">
          {record && (
            <SaveNotices
              subject={subject}
              conflict={record.conflict}
              loadDiskError={record.loadDiskError}
              error={record.error}
              onKeepMine={() => choose("keepMine")}
              onLoadDisk={() => choose("loadDisk")}
              onDiscard={discard}
            />
          )}
        </div>
        <div className="relative min-h-0 flex-1">
          {/* Hidden, not unmounted or `display: none`: a measured editor keeps its scroll. */}
          {used && (
            <div ref={containerRef} className={showEditor ? "absolute inset-0" : "invisible absolute inset-0"} />
          )}
          {!showEditor && (
            <div
              ref={readingRef}
              tabIndex={-1}
              data-scrollable
              // Shift+Tab has to reach the choices of the notice above.
              {...(record?.conflict ? { [NATIVE_TAB_ATTR]: "" } : {})}
              onScroll={(e) => (readingTop.current = e.currentTarget.scrollTop)}
              className="absolute inset-0 overflow-y-auto outline-none"
            >
              {gone
                ? goneView
                : record
                  ? children(record.text)
                  : loadError !== null
                    ? failedView(loadError)
                    : loadingView}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
