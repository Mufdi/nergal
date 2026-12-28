import { useCallback, useEffect, useRef, useState } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { ExternalLink, Pin, PinOff } from "lucide-react";
import { activeWorkspaceAtom, activeSessionIdAtom } from "@/stores/workspace";
import { EditToggle } from "@/components/editor/EditToggle";
import { LivePreviewToggle } from "@/components/editor/LivePreviewToggle";
import { SavedDocView } from "@/components/editor/SavedDocView";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import { activeSessionPinnedNotesAtom, pinNoteAtom, unpinNoteAtom } from "@/stores/pinnedNotes";
import { activeTabStateAtom, setTabEditingAction, setTabPathAction } from "@/stores/rightPanel";
import { livePreviewAtom, toggleLivePreview } from "@/stores/livePreview";
import { attachDoc, vaultDocKey, vaultDocSource, type DocViewState } from "@/stores/savedDocs";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { holdNoteOffers, noteName } from "@/stores/obsidian";
import { focusZoneAtom } from "@/stores/shortcuts";
import { toastsAtom } from "@/stores/toast";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { TranslateButton, TranslationNotice } from "@/components/plan/TranslationControls";
import { useTranslation } from "@/hooks/useTranslation";
import { openInObsidian } from "@/lib/obsidian";
import { openObsidianHref } from "@/lib/markdown/obsidianMarkdown";
import { diskContent, isPending, loadText } from "@/lib/fileAutosaveRules";
import { fenceFrontmatter, TOGGLE_DOC_EDIT_EVENT } from "@/lib/markdownPreview";
import { invoke } from "@/lib/tauri";

const HEADER_BUTTON =
  "flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring";

const ISSUE_NOTE = /(^|[\\/])Linear[\\/]FRI-\d+\.md$/;

function readOnlyReason(path: string, { record, loadError, gone }: DocViewState): string | null {
  // Unsaved text always keeps its editor.
  if (record && isPending(record)) return null;
  if (gone) return "This note no longer exists.";
  if (!record) return loadError === null ? null : "This note could not be read.";
  if (!path.endsWith(".md")) return "Only Markdown notes can be edited.";
  if (ISSUE_NOTE.test(path)) return "Issue notes are edited in the Linear panel.";
  // A save writes one line ending everywhere, which would rewrite lines the user did not edit.
  if (diskContent(loadText(record.disk)) !== record.disk) return "This note mixes line endings. Edit it in Obsidian.";
  return null;
}

/// Pull the `file` param out of an `obsidian://open?...&file=…` href.
function wikilinkTarget(href: string): string | null {
  try {
    return new URL(href).searchParams.get("file");
  } catch {
    const m = href.match(/[?&]file=([^&]+)/);
    return m ? decodeURIComponent(m[1]) : null;
  }
}

/// A single vault note inside an `obsidiannote` document tab: a reading view and an editor.
/// Wikilinks navigate by swapping the tab's own path (stays in the same tab), Ctrl/Cmd+click
/// opens Obsidian.
export function ObsidianNoteView({ tabId, path }: { tabId: string; path: string }) {
  const workspaceId = useAtomValue(activeWorkspaceAtom)?.id;
  if (!workspaceId) return null;
  const docKey = vaultDocKey(workspaceId, path);
  // One view per document: its editor, history and cursor never pass to another one.
  return <NoteDocument key={docKey} docKey={docKey} workspaceId={workspaceId} tabId={tabId} path={path} />;
}

interface NoteDocumentProps {
  docKey: string;
  workspaceId: string;
  tabId: string;
  path: string;
}

function NoteDocument({ docKey, workspaceId, tabId, path }: NoteDocumentProps) {
  const sessionId = useAtomValue(activeSessionIdAtom);
  const pinned = useAtomValue(activeSessionPinnedNotesAtom);
  const pinNote = useSetAtom(pinNoteAtom);
  const unpinNote = useSetAtom(unpinNoteAtom);
  const setTabPath = useSetAtom(setTabPathAction);
  const setToasts = useSetAtom(toastsAtom);
  const focusZone = useAtomValue(focusZoneAtom);

  const setTabEditing = useSetAtom(setTabEditingAction);
  const live = useAtomValue(livePreviewAtom);
  const editing = useAtomValue(activeTabStateAtom).tabs.find((t) => t.id === tabId)?.data?.editing === docKey;

  const [switched, setSwitched] = useState(0);
  const [docState, setDocState] = useState<DocViewState>({ record: null, loadError: null, gone: false });
  const rootRef = useRef<HTMLDivElement>(null);
  const isPinned = pinned.includes(path);
  const docId = sessionId ? `note:${sessionId}:${path}` : null;
  const translationView = useTranslation({
    docId,
    // None while the editor shows: an edited text is never translated.
    loaded:
      docId && !editing && docState.record && !docState.gone
        ? { docId, text: fenceFrontmatter(docState.record.text) }
        : null,
    sessionId,
    fallbackRef: rootRef,
  });

  const toggleEditing = useCallback(() => {
    setTabEditing({ tabId, editing: editing ? null : docKey });
    setSwitched((n) => n + 1);
  }, [setTabEditing, tabId, editing, docKey]);

  const closeEditor = useCallback(() => setTabEditing({ tabId, editing: null }), [setTabEditing, tabId]);

  useEffect(() => {
    function onToggle(event: Event) {
      event.preventDefault();
      const reason = readOnlyReason(path, docState);
      if (reason !== null) setToasts({ message: reason, type: "info" });
      else if (docState.record) toggleEditing();
    }
    document.addEventListener(TOGGLE_DOC_EDIT_EVENT, onToggle);
    return () => document.removeEventListener(TOGGLE_DOC_EDIT_EVENT, onToggle);
  }, [path, docState, toggleEditing, setToasts]);

  // Contextual single-key verbs (`p` pin/unpin, `o` open in Obsidian), like the
  // conflict panel's o/t/b letters — only while the panel holds focus, never
  // from the terminal.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (focusZone !== "panel") return;
      const target = e.target as HTMLElement | null;
      // The body of the note is focused only after it closed by itself, while the user was typing.
      if (
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.hasAttribute("data-saved-doc") ||
        target?.closest(".cm-editor")
      ) {
        return;
      }
      const bare = !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey;
      if (e.code === "KeyP" && bare) {
        e.preventDefault();
        if (!sessionId) return;
        if (isPinned) unpinNote({ sessionId, path });
        else pinNote({ sessionId, path });
      } else if (e.code === "KeyO" && bare) {
        e.preventDefault();
        openInObsidian(workspaceId, path).catch((err) =>
          setToasts({ message: "Open in Obsidian failed", description: String(err), type: "error" }),
        );
      }
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focusZone, sessionId, isPinned, path, pinNote, unpinNote, workspaceId, setToasts]);

  const onWikilinkNavigate = useCallback(
    async (href: string) => {
      const name = wikilinkTarget(href);
      if (!name) {
        openObsidianHref(href);
        return;
      }
      try {
        const resolved = await invoke<string | null>("resolve_vault_note", {
          workspaceId,
          name,
        });
        if (resolved) {
          // The next note replaces the focused link, which would drop the focus out of the panel.
          const root = rootRef.current;
          if (resolved !== path && root?.contains(document.activeElement)) {
            root.parentElement?.closest<HTMLElement>("[tabindex]")?.focus({ preventScroll: true });
          }
          setTabPath({ tabId, path: resolved });
        } else openObsidianHref(href);
      } catch {
        openObsidianHref(href);
      }
    },
    [workspaceId, tabId, path, setTabPath],
  );

  return (
    <div ref={rootRef} tabIndex={-1} className="flex h-full flex-col outline-none">
      <SavedDocView
        docKey={docKey}
        attach={(listener) => attachDoc(vaultDocSource(workspaceId, path), listener)}
        subject="note"
        goneView={
          <p role="status" className="px-4 py-6 text-center text-xs text-secondary-foreground">
            This note no longer exists.
          </p>
        }
        failedView={(error) => (
          <div
            role="alert"
            className="border-b border-destructive/30 bg-destructive/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]"
          >
            Could not open the note: {error}
          </div>
        )}
        loadingView={
          <div className="flex flex-col items-center justify-center gap-2 px-6 py-6">
            <ProgressBar className="max-w-32" />
            <span className="text-xs text-muted-foreground">Loading…</span>
          </div>
        }
        editing={editing}
        readOnlyReason={(state) => readOnlyReason(path, state)}
        onEditorRefused={closeEditor}
        switched={switched}
        onState={setDocState}
        holdWhileEditing={() => holdNoteOffers(path)}
        header={(state) => (
          <>
            <div className="flex shrink-0 flex-wrap items-center justify-end gap-2 border-b border-border/50 px-3 py-1.5">
              <Tooltip>
                <TooltipTrigger
                  render={<span className="min-w-0 flex-1 truncate text-[11px] font-medium text-foreground/80" />}
                >
                  {noteName(path)}
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">{path}</TooltipContent>
              </Tooltip>
              <TranslateButton view={translationView} />
              {editing && <LivePreviewToggle live={live} onToggle={toggleLivePreview} shortcut={false} />}
              <EditToggle editing={editing} readOnlyReason={readOnlyReason(path, state)} onToggle={toggleEditing} />
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      type="button"
                      onClick={() =>
                        sessionId &&
                        (isPinned ? unpinNote({ sessionId, path }) : pinNote({ sessionId, path }))
                      }
                      disabled={!sessionId}
                      aria-label={isPinned ? "Unpin from session" : "Pin to session"}
                      className={`${HEADER_BUTTON} disabled:opacity-50`}
                    />
                  }
                >
                  {isPinned ? <PinOff size={12} /> : <Pin size={12} />}
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">{isPinned ? "Unpin from session (P)" : "Pin to session (P)"}</TooltipContent>
              </Tooltip>
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      type="button"
                      onClick={() =>
                        openInObsidian(workspaceId, path).catch((err) =>
                          setToasts({ message: "Open in Obsidian failed", description: String(err), type: "error" }),
                        )
                      }
                      aria-label="Open in Obsidian"
                      className={HEADER_BUTTON}
                    />
                  }
                >
                  <ExternalLink size={12} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Open in Obsidian (O)</TooltipContent>
              </Tooltip>
            </div>
            <TranslationNotice view={translationView} />
          </>
        )}
      >
        {(text) => (
          <MarkdownView
            content={fenceFrontmatter(text)}
            onWikilinkNavigate={onWikilinkNavigate}
            translation={translationView.translation}
          />
        )}
      </SavedDocView>
    </div>
  );
}
