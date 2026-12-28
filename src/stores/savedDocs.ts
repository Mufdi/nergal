import { invoke } from "@/lib/tauri";
import { createSavedText, type SavedText } from "@/lib/savedText";
import { isPending, type SaveOutcome, type SaveWrite, type TextRecord } from "@/lib/fileAutosaveRules";
import { atom } from "jotai";
import { registerNoteWork } from "@/lib/fileWork";
import { appStore } from "./jotaiStore";
import { noteName } from "./obsidian";
import { onSessionPruned } from "./sessionScope";
import {
  announceUnseen,
  clearUnseenToast,
  copyForExit,
  copyForPrune,
  isHeldPending,
  needsExitCopy,
  saveWithinLimit,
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
  /// While paused, the shown text does not follow the file. Saves go on.
  setPaused: (paused: boolean) => void;
  detach: () => void;
}

type Listener = (state: DocViewState) => void;

export interface DocSource {
  key: string;
  /// Session whose removal ends the document, `null` for a file that belongs to none.
  owner: string | null;
  artifact?: { changeName: string; artifactPath: string };
  name: string;
  subject: "note" | "file";
  recoveryPath: string;
  read: () => Promise<string | null>;
  write: (write: SaveWrite) => Promise<SaveOutcome>;
}

export function vaultDocKey(workspaceId: string, path: string): string {
  return JSON.stringify(["vault", workspaceId, path]);
}

export function vaultDocSource(workspaceId: string, path: string): DocSource {
  return {
    key: vaultDocKey(workspaceId, path),
    owner: null,
    name: noteName(path),
    subject: "note",
    recoveryPath: path,
    read: () => invoke<string | null>("read_vault_note", { workspaceId, path }),
    write: (write) => invoke<SaveOutcome>("save_vault_note", { workspaceId, path, ...write }),
  };
}

export function specDocKey(sessionId: string, changeName: string, artifactPath: string): string {
  return JSON.stringify(["spec", sessionId, changeName, artifactPath]);
}

export function specDocSource(sessionId: string, changeName: string, artifactPath: string): DocSource {
  const file = { sessionId, changeName, artifactPath };
  return {
    key: specDocKey(sessionId, changeName, artifactPath),
    owner: sessionId,
    artifact: { changeName, artifactPath },
    name: `${changeName}/${artifactPath}`,
    subject: "file",
    // With an openspec folder outside the repository the path is only a label.
    recoveryPath: `openspec/changes/${changeName}/${artifactPath}`,
    read: () => invoke<string | null>("read_openspec_artifact", file),
    write: (write) => invoke<SaveOutcome>("write_openspec_artifact", { ...file, ...write }),
  };
}

interface Doc extends HeldText {
  source: DocSource;
  saved: SavedText;
  listeners: Set<Listener>;
  gone: boolean;
  poll: ReturnType<typeof setInterval> | null;
  polling: boolean;
  paused: boolean;
  readFailed: boolean;
}

const docs = new Map<string, Doc>();

export interface HeldArtifact {
  sessionId: string;
  changeName: string;
  artifactPath: string;
}

export const heldArtifactsAtom = atom<HeldArtifact[]>([]);

function refreshHeld(): void {
  const next = [...docs.values()].flatMap(({ source, saved }) =>
    source.owner !== null && source.artifact && saved.record && isPending(saved.record)
      ? [{ sessionId: source.owner, ...source.artifact }]
      : [],
  );
  if (JSON.stringify(next) !== JSON.stringify(appStore.get(heldArtifactsAtom))) appStore.set(heldArtifactsAtom, next);
}

const toastId = (key: string) => `saved-doc-${key}`;
const failedCopyKey = (doc: Doc) => `doc:${doc.source.key}`;
const isHeld = (doc: Doc) => docs.get(doc.source.key) === doc;
const recoveryPlace = (doc: Doc) => ({ sessionId: doc.source.owner ?? "vault", path: doc.source.recoveryPath });

function viewState(doc: Doc): DocViewState {
  const { record, loadError } = doc.saved;
  return { record, loadError, gone: doc.gone && !(record && isPending(record)) };
}

function publish(doc: Doc): void {
  if (!isHeld(doc)) return;
  refreshHeld();
  const state = viewState(doc);
  for (const listener of doc.listeners) listener(state);
  const { key, name, subject } = doc.source;
  announceUnseen(doc, { id: toastId(key), name: () => name, subject, duration: null });
  dropIfIdle(doc);
}

function stopPoll(doc: Doc): void {
  if (doc.poll === null) return;
  clearInterval(doc.poll);
  doc.poll = null;
}

function drop(doc: Doc): void {
  if (!isHeld(doc)) return;
  stopPoll(doc);
  doc.saved.drop();
  clearUnseenToast(doc, toastId(doc.source.key));
  docs.delete(doc.source.key);
  refreshHeld();
}

function dropIfIdle(doc: Doc): void {
  if (doc.listeners.size === 0 && !isHeldPending(doc)) drop(doc);
}

function docOf(source: DocSource): Doc {
  const held = docs.get(source.key);
  if (held) return held;

  // The flag falls before the record changes, so no view sees new text on a note that is gone.
  const found = () => {
    if (!doc.gone) return;
    doc.gone = false;
    publish(doc);
  };
  const doc: Doc = {
    source,
    saved: createSavedText({
      read: async () => {
        const text = await source.read();
        if (text !== null) found();
        return text;
      },
      write: async (write) => {
        const outcome = await source.write(write);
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
    paused: false,
    readFailed: false,
    toast: null,
    exitCopy: null,
  };
  docs.set(source.key, doc);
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
  if (doc.paused || doc.polling || busy(doc.saved.record)) return;
  doc.polling = true;
  try {
    const disk = await doc.source.read();
    doc.readFailed = false;
    const record = doc.saved.record;
    if (!isHeld(doc) || doc.paused || busy(record)) return;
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
  doc.paused = false;
  clearUnseenToast(doc, toastId(doc.source.key));
  doc.poll ??= setInterval(() => void poll(doc), POLL_MS);
  listener(viewState(doc));
  // A held text is read again, because the file may have changed while nothing showed it.
  void (doc.saved.record ? doc.saved.diskChanged() : doc.saved.open());
}

export function attachDoc(source: DocSource, listener: Listener): DocHandle {
  show(docOf(source), listener);
  // Looked up on each call: a discard replaces the document under an attached view.
  const current = () => docs.get(source.key);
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
      const next = docOf(source);
      for (const each of listeners) show(next, each);
    },
    setPaused: (paused) => {
      const doc = current();
      if (!doc || doc.paused === paused) return;
      doc.paused = paused;
      if (!paused) void poll(doc);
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

/// Set from the start of an exit until it is called off.
let exitRunning = false;
let exiting: Promise<void> | null = null;
const copiesInFlight = new Set<Promise<void>>();

const docsOf = (sessionIds: string[]) =>
  [...docs.values()].filter((doc) => doc.source.owner !== null && sessionIds.includes(doc.source.owner));

function copyBeforePrune(sessionIds: string[]): Promise<void> | null {
  const targets = docsOf(sessionIds).filter(needsExitCopy);
  if (targets.length === 0) return null;
  // The exit marks what it copies; waiting for it keeps one copy per text.
  if (exiting) return exiting.then(() => copyBeforePrune(sessionIds) ?? undefined);
  const run = copyForPrune(targets, recoveryPlace, failedCopyKey, () => exitRunning).catch((err: unknown) =>
    console.error("[savedDocs] copy failed:", err),
  );
  copiesInFlight.add(run);
  void run.then(() => copiesInFlight.delete(run));
  return run;
}

function flushForExit(): Promise<void> | null {
  exitRunning = true;
  const targets = [...docs.values()].filter(needsExitCopy);
  if (targets.length === 0 && copiesInFlight.size === 0) return null;
  exiting = copyForExit(targets, recoveryPlace, "saved document", { running: copiesInFlight, isHeld })
    .catch((err: unknown) => console.error("[savedDocs] exit flush failed:", err))
    .finally(() => {
      exiting = null;
    });
  return exiting;
}

registerNoteWork({
  flushForExit,
  copyBeforePrune,
  saveSession: (sessionId) => {
    const targets = docsOf([sessionId]).filter(isHeldPending);
    return targets.length === 0 ? null : saveWithinLimit(targets);
  },
  clearExitMarks: () => {
    exitRunning = false;
    for (const doc of docs.values()) doc.exitCopy = null;
  },
});

onSessionPruned((sessionId) => {
  for (const doc of docsOf([sessionId])) drop(doc);
});
