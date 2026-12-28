import { invoke } from "@/lib/tauri";
import { createSavedText, type SavedText } from "@/lib/savedText";
import { isPending, type SaveOutcome, type TextRecord } from "@/lib/fileAutosaveRules";
import { registerNoteWork } from "@/lib/fileWork";
import { noteName } from "./obsidian";
import {
  announceUnseen,
  clearUnseenToast,
  copyForExit,
  isHeldPending,
  needsExitCopy,
  type HeldText,
} from "./savedTextWork";

const AUTOSAVE_DEBOUNCE_MS = 300;
const POLL_MS = 2_000;

export interface DocViewState {
  record: TextRecord | null;
  loadError: string | null;
  /// The file is not there and there is no unsaved text.
  gone: boolean;
}

export interface DocHandle {
  text: () => string;
  edit: (text: string) => void;
  keepMine: () => void;
  loadDisk: () => void;
  save: () => Promise<boolean>;
  /// Drops the unsaved text: only for an explicit click.
  discard: () => void;
  detach: () => void;
}

type Listener = (state: DocViewState) => void;

interface Doc extends HeldText {
  key: string;
  workspaceId: string;
  path: string;
  saved: SavedText;
  listeners: Set<Listener>;
  gone: boolean;
  poll: ReturnType<typeof setInterval> | null;
  polling: boolean;
  readFailed: boolean;
}

const docs = new Map<string, Doc>();

export function vaultDocKey(workspaceId: string, path: string): string {
  return JSON.stringify(["vault", workspaceId, path]);
}

const toastId = (key: string) => `vault-note-${key}`;

function viewState(doc: Doc): DocViewState {
  const { record, loadError } = doc.saved;
  return { record, loadError, gone: doc.gone && !(record && isPending(record)) };
}

function publish(doc: Doc): void {
  if (docs.get(doc.key) !== doc) return;
  const state = viewState(doc);
  for (const listener of doc.listeners) listener(state);
  announceUnseen(doc, { id: toastId(doc.key), name: () => noteName(doc.path), duration: null });
  dropIfIdle(doc);
}

function stopPoll(doc: Doc): void {
  if (doc.poll === null) return;
  clearInterval(doc.poll);
  doc.poll = null;
}

function drop(doc: Doc): void {
  if (docs.get(doc.key) !== doc) return;
  stopPoll(doc);
  doc.saved.drop();
  clearUnseenToast(doc, toastId(doc.key));
  docs.delete(doc.key);
}

function dropIfIdle(doc: Doc): void {
  if (doc.listeners.size === 0 && !isHeldPending(doc)) drop(doc);
}

function docOf(workspaceId: string, path: string): Doc {
  const key = vaultDocKey(workspaceId, path);
  const held = docs.get(key);
  if (held) return held;

  const read = () => invoke<string | null>("read_vault_note", { workspaceId, path });
  // The flag falls before the record changes, so no view sees new text on a note that is gone.
  const found = () => {
    if (!doc.gone) return;
    doc.gone = false;
    publish(doc);
  };
  const doc: Doc = {
    key,
    workspaceId,
    path,
    saved: createSavedText({
      read: async () => {
        const text = await read();
        if (text !== null) found();
        return text;
      },
      write: async (write) => {
        const outcome = await invoke<SaveOutcome>("save_vault_note", { workspaceId, path, ...write });
        if (outcome.status === "written") doc.gone = false;
        return outcome;
      },
      delayMs: AUTOSAVE_DEBOUNCE_MS,
      onChange: () => publish(doc),
      onMissing: async () => {
        doc.gone = true;
        publish(doc);
      },
    }),
    listeners: new Set(),
    gone: false,
    poll: null,
    polling: false,
    readFailed: false,
    toast: null,
    exitCopy: null,
  };
  docs.set(key, doc);
  return doc;
}

/// The text the controller last judged the file to hold, `null` for no file.
function judgedDisk(doc: Doc, record: TextRecord): string | null {
  if (doc.gone || record.conflict?.kind === "deleted") return null;
  return record.conflict?.kind === "changed" ? record.conflict.disk : record.disk;
}

/// Only compares, and wakes the controller when there is news: waking it on each pass would commit
/// a new conflict record, retry a failed save and clear a load error, every two seconds.
async function poll(doc: Doc): Promise<void> {
  const busy = (record: TextRecord | null) => record !== null && (record.saving || record.error !== null);
  if (doc.polling || busy(doc.saved.record)) return;
  doc.polling = true;
  try {
    const disk = await invoke<string | null>("read_vault_note", { workspaceId: doc.workspaceId, path: doc.path });
    doc.readFailed = false;
    const record = doc.saved.record;
    if (docs.get(doc.key) !== doc || busy(record)) return;
    if (!record) {
      if (disk !== null || !doc.gone) await doc.saved.open();
    } else if (disk !== judgedDisk(doc, record)) {
      await doc.saved.diskChanged();
    }
  } catch (err) {
    if (!doc.readFailed) console.warn("[savedDocs] read failed:", err);
    doc.readFailed = true;
  } finally {
    doc.polling = false;
  }
}

function show(doc: Doc, listener: Listener): void {
  doc.listeners.add(listener);
  clearUnseenToast(doc, toastId(doc.key));
  doc.poll ??= setInterval(() => void poll(doc), POLL_MS);
  listener(viewState(doc));
  // A held text is read again, because the file may have changed while nothing showed it.
  void (doc.saved.record ? doc.saved.diskChanged() : doc.saved.open());
}

export function attachVaultDoc(workspaceId: string, path: string, listener: Listener): DocHandle {
  const key = vaultDocKey(workspaceId, path);
  show(docOf(workspaceId, path), listener);
  // Looked up on each call: a discard replaces the document under an attached view.
  const current = () => docs.get(key);
  return {
    text: () => current()?.saved.record?.text ?? "",
    edit: (text) => current()?.saved.edit(text),
    keepMine: () => current()?.saved.keepMine(),
    loadDisk: () => current()?.saved.loadDisk(),
    save: () => current()?.saved.save() ?? Promise.resolve(true),
    discard: () => {
      const doc = current();
      if (!doc) return;
      const listeners = [...doc.listeners];
      drop(doc);
      if (listeners.length === 0) return;
      const next = docOf(workspaceId, path);
      for (const each of listeners) show(next, each);
    },
    detach: () => {
      const doc = current();
      if (!doc?.listeners.delete(listener)) return;
      if (doc.listeners.size === 0) stopPoll(doc);
      void doc.saved.save();
      // A conflict has nothing to save, so no change would raise its message.
      publish(doc);
    },
  };
}

export function hasPendingDocWork(): boolean {
  return [...docs.values()].some(isHeldPending);
}

registerNoteWork({
  flushForExit: () => {
    const targets = [...docs.values()].filter(needsExitCopy);
    if (targets.length === 0) return null;
    return copyForExit(targets, (doc) => ({ sessionId: "vault", path: doc.path }), "vault note").catch(
      (err: unknown) => console.error("[savedDocs] exit flush failed:", err),
    );
  },
  clearExitMarks: () => {
    for (const doc of docs.values()) doc.exitCopy = null;
  },
});
