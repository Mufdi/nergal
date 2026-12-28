import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { keymap, type EditorView } from "@codemirror/view";
import { SaveNotices } from "@/components/editor/SaveNotices";
import { remeasureOnTextScale } from "@/components/editor/textScaleMeasure";
import { storeTextFollower, useMarkdownEditor } from "@/components/editor/useMarkdownEditor";
import { frontmatterSource } from "@/lib/livePreview";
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

  // Kept once used, so undo, cursor and scroll survive the reading view.
  const [used, setUsed] = useState(false);
  if (showEditor && !used) setUsed(true);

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
  const [extensions] = useState(() => [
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
  });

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

  // No key may reach an editor that is not on screen.
  useLayoutEffect(() => {
    const focused = document.activeElement;
    if (showEditor || !(focused instanceof HTMLElement) || !containerRef.current?.contains(focused)) return;
    focused.blur();
    focusBody(bodyRef.current);
  }, [showEditor, containerRef]);

  // A switch waits here until its view exists: the editor needs the text first.
  const handled = useRef(switched);
  useEffect(() => {
    if (switched === handled.current) return;
    if (editing && !showEditor) return;
    handled.current = switched;
    focusIfPanelZone(showEditor ? viewRef.current?.contentDOM : readingRef.current);
  }, [switched, editing, showEditor]);

  useEffect(() => {
    if (!showEditor || !holdWhileEditing) return;
    const release = holdWhileEditing();
    return () => release(handleRef.current?.save() ?? Promise.resolve());
  }, [showEditor]);

  // The notice unmounts with the choice, which would leave the focus on nothing.
  function choose(how: "keepMine" | "loadDisk") {
    handleRef.current?.[how]();
    focusIfPanelZone(showEditor ? viewRef.current?.contentDOM : readingRef.current);
  }

  function discard() {
    handleRef.current?.discard();
    focusBody(bodyRef.current);
  }

  return (
    <>
      {header?.(state)}
      <div ref={bodyRef} data-saved-doc className="flex min-h-0 flex-1 flex-col outline-none">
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
        <div className="relative min-h-0 flex-1">
          {/* Hidden, not unmounted or `display: none`: a measured editor keeps its scroll. */}
          {used && (
            <div ref={containerRef} className={showEditor ? "absolute inset-0" : "invisible absolute inset-0"} />
          )}
          {!showEditor && (
            <div ref={readingRef} tabIndex={-1} data-scrollable className="absolute inset-0 overflow-y-auto outline-none">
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
