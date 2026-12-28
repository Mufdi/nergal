import { useEffect, useRef, useState } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import type { EditorView } from "@codemirror/view";
import { SaveNotices } from "@/components/editor/SaveNotices";
import { storeTextFollower, useMarkdownEditor } from "@/components/editor/useMarkdownEditor";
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
import { registerMountedEditor } from "./mountedEditors";

interface ScratchpadEditorProps {
  tabId: string;
}

export function ScratchpadEditor({ tabId }: ScratchpadEditorProps) {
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
  const { extension: mentionExtension, overlay: mentionOverlay } = useCodeMirrorMentionPicker();

  useEffect(() => {
    const releaseMounted = registerMountedEditor(tabId);
    const follow = storeTextFollower(viewRef);
    const handle = attachNote(tabId, (state) => {
      follow(state.record);
      setNote(state);
    });
    handleRef.current = handle;
    return () => {
      releaseMounted();
      handle.detach();
    };
  }, [tabId]);

  // After the attach effect, so a new view reads the text of the attached note.
  const containerRef = useMarkdownEditor({
    viewRef,
    docKey: tabId,
    ready,
    handleRef,
    fontSize: "13px",
    extensions: mentionExtension,
    initialCursor: () => appStore.get(scratchpadCursorAtom)[tabId],
    onCreate: (view) => view.focus(),
    onClose: (cursor) => appStore.set(scratchpadCursorAtom, (prev) => ({ ...prev, [tabId]: cursor })),
    onSelection: setSelection,
  });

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
