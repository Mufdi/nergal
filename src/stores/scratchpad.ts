import { atom } from "jotai";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@/lib/tauri";
import { pushBounded } from "@/lib/boundedRecord";
import { appStore } from "./jotaiStore";
import { dismissToast, toastsAtom } from "./toast";
import { createSavedText, type SavedText } from "@/lib/savedText";
import { diskContent, isPending, type SaveOutcome, type TextRecord } from "@/lib/fileAutosaveRules";
import { registerNoteWork } from "@/lib/fileWork";
import { writeRecoveryCopy } from "./fileRecovery";

/// Backend payload returned by `scratchpad_list_tabs`.
export interface ScratchTab {
  tab_id: string;
  position: number;
  last_modified_ms: number;
}

/// Geometry persisted per floating panel. Coordinates in CSS pixels relative
/// to the viewport at the time of save.
export interface FloatingGeometry {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const SCRATCHPAD_PANEL_ID = "scratchpad";
export const DEFAULT_GEOMETRY: FloatingGeometry = {
  x: 200,
  y: 150,
  width: 520,
  height: 420,
};
export const DEFAULT_OPACITY = 0.9;
/// Soft cap; UI shows a warning badge when reached. The backend imposes no
/// limit — this is purely for tab-bar legibility.
export const MAX_TABS_SOFT = 50;

export const scratchpadOpenAtom = atom(false);
export const scratchpadTabsAtom = atom<ScratchTab[]>([]);
export const scratchpadActiveTabIdAtom = atom<string | null>(null);

/// The three records below mirror the note controllers; only this module writes them.
export const scratchpadContentAtom = atom<Record<string, string>>({});

/// True while a note has text that is not on disk. Agents are refused for such a note.
export const scratchpadDirtyAtom = atom<Record<string, boolean>>({});

export const scratchpadConflictAtom = atom<Record<string, boolean>>({});

export const scratchpadGeometryAtom = atom<FloatingGeometry>(DEFAULT_GEOMETRY);
export const scratchpadOpacityAtom = atom<number>(DEFAULT_OPACITY);

/// Currently configured scratchpad directory (canonicalized by the backend).
export const scratchpadPathAtom = atom<string>("");

/// Selection text inside the active scratchpad editor. Updated on every
/// CodeMirror selection change. Exposed for future send-to-prompt adapter
/// (composes with `activeSessionIdAtom` from outside this store).
export const currentScratchpadSelectionAtom = atom<string>("");

/// In-memory stack of recently soft-deleted tab ids in this session.
/// Drives Ctrl+Shift+T restore. Files still live in `.trash/` until purge.
export const closedScratchTabsAtom = atom<string[]>([]);
const CLOSED_SCRATCH_TABS_MAX = 30;

/// Bumped each time the scratchpad panel becomes visible, so the editor
/// can re-focus reliably even when the active tab id hasn't changed.
export const scratchpadFocusSignalAtom = atom(0);

/// Per-tab caret offset (in document chars) captured at editor unmount.
/// In-memory only — lost on app restart. Falls back to doc end when missing
/// so a fresh open lands the cursor at the bottom of the note instead of
/// jumping to row 0.
export const scratchpadCursorAtom = atom<Record<string, number>>({});

function pushToast(kind: "info" | "error" | "success", message: string) {
  appStore.set(toastsAtom, { type: kind, message });
}

/// Compute display name "Scratch N" from position. Pure function of the
/// in-memory tab list at render time; no persistence.
export function displayNameFor(tab: ScratchTab): string {
  return `Scratch ${tab.position + 1}`;
}

const AUTOSAVE_DEBOUNCE_MS = 300;
const SAVE_LIMIT_MS = 2_000;
const UNSAVED_REFUSAL = "A scratchpad note has unsaved text. Resolve it first.";

export interface NoteViewState {
  record: TextRecord | null;
  loadError: string | null;
  /// A close found text that cannot be saved.
  closeRefused: boolean;
}

export interface NoteHandle {
  text: () => string;
  edit: (text: string) => void;
  keepMine: () => void;
  loadDisk: () => void;
  /// Drops the unsaved text: only for an explicit click.
  closeWithoutSaving: () => void;
  detach: () => void;
}

interface Note {
  tabId: string;
  saved: SavedText;
  listeners: Set<(state: NoteViewState) => void>;
  closeRefused: boolean;
  closing: boolean;
  /// Last tab entry the list held, to keep the tab of a note whose file is gone.
  tab: ScratchTab | null;
  toast: string | null;
  /// Text that the current exit already copied.
  exitCopy: string | null;
}

const notes = new Map<string, Note>();

const isNotePending = (note: Note) => note.saved.record !== null && isPending(note.saved.record);
const toastId = (tabId: string) => `scratchpad-note-${tabId}`;

function viewState(note: Note): NoteViewState {
  return { record: note.saved.record, loadError: note.saved.loadError, closeRefused: note.closeRefused };
}

function isListed(tabId: string): boolean {
  return appStore.get(scratchpadTabsAtom).some((t) => t.tab_id === tabId);
}

function insertTab(tabs: ScratchTab[], tab: ScratchTab): ScratchTab[] {
  const next = [...tabs];
  next.splice(Math.min(tab.position, next.length), 0, tab);
  return next.map((t, position) => ({ ...t, position }));
}

function without<T>(record: Record<string, T>, key: string): Record<string, T> {
  const next = { ...record };
  delete next[key];
  return next;
}

function setEntry<T>(prev: Record<string, T>, key: string, value: T): Record<string, T> {
  return prev[key] === value ? prev : { ...prev, [key]: value };
}

function clearNoteToast(note: Note): void {
  if (note.toast === null) return;
  note.toast = null;
  dismissToast(toastId(note.tabId));
}

/// A note without an editor has no place for its notice.
function announce(note: Note): void {
  const record = note.saved.record;
  const problem = record?.conflict?.kind ?? record?.error ?? null;
  if (problem === null || note.listeners.size > 0) return clearNoteToast(note);
  if (note.toast === problem) return;
  note.toast = problem;
  const tab = appStore.get(scratchpadTabsAtom).find((t) => t.tab_id === note.tabId) ?? note.tab;
  const name = tab ? displayNameFor(tab) : "A scratchpad note";
  appStore.set(toastsAtom, {
    id: toastId(note.tabId),
    type: "error",
    message: record?.conflict
      ? `${name} ${record.conflict.kind === "changed" ? "changed on disk" : "was deleted"}`
      : `${name} was not saved`,
    description: record?.conflict ? "Autosave is paused. Open the note to choose a version." : problem,
  });
}

function publish(note: Note): void {
  if (notes.get(note.tabId) !== note) return;
  const { tabId } = note;
  const record = note.saved.record;
  if (!isNotePending(note)) note.closeRefused = false;
  if (record) {
    appStore.set(scratchpadContentAtom, (prev) => setEntry(prev, tabId, record.text));
    appStore.set(scratchpadDirtyAtom, (prev) => setEntry(prev, tabId, isPending(record)));
    appStore.set(scratchpadConflictAtom, (prev) => setEntry(prev, tabId, record.conflict !== null));
  }
  // Typed after the list dropped the tab: the tab comes back, or the text would have no place.
  if (isNotePending(note) && !isListed(tabId) && note.tab) {
    const tab = note.tab;
    appStore.set(scratchpadTabsAtom, (prev) => insertTab(prev, tab));
  }
  const state = viewState(note);
  for (const listener of note.listeners) listener(state);
  announce(note);
  dropIfGone(note);
}

function drop(note: Note): void {
  if (notes.get(note.tabId) !== note) return;
  note.saved.drop();
  clearNoteToast(note);
  notes.delete(note.tabId);
  appStore.set(scratchpadContentAtom, (prev) => without(prev, note.tabId));
  appStore.set(scratchpadDirtyAtom, (prev) => without(prev, note.tabId));
  appStore.set(scratchpadConflictAtom, (prev) => without(prev, note.tabId));
}

/// An attached note stays even when its tab left the list: its editor still takes keys.
function dropIfGone(note: Note): void {
  if (note.tab && note.listeners.size === 0 && !isNotePending(note) && !isListed(note.tabId)) drop(note);
}

function noteOf(tabId: string): Note {
  const held = notes.get(tabId);
  if (held) return held;
  const note: Note = {
    tabId,
    saved: createSavedText({
      read: () => invoke<string | null>("scratchpad_read_tab", { tabId }),
      write: (write) => invoke<SaveOutcome>("scratchpad_write_tab", { tabId, ...write }),
      delayMs: AUTOSAVE_DEBOUNCE_MS,
      onChange: () => publish(note),
      onMissing: () => reloadTabsFromBackend(),
    }),
    listeners: new Set(),
    closeRefused: false,
    closing: false,
    tab: appStore.get(scratchpadTabsAtom).find((t) => t.tab_id === tabId) ?? null,
    toast: null,
    exitCopy: null,
  };
  notes.set(tabId, note);
  return note;
}

export function attachNote(tabId: string, listener: (state: NoteViewState) => void): NoteHandle {
  const note = noteOf(tabId);
  note.listeners.add(listener);
  clearNoteToast(note);
  listener(viewState(note));
  // A held text is read again: the watcher may have missed a change.
  void (note.saved.record ? note.saved.diskChanged() : note.saved.open());
  return {
    text: () => note.saved.record?.text ?? "",
    edit: (text) => note.saved.edit(text),
    keepMine: () => note.saved.keepMine(),
    loadDisk: () => note.saved.loadDisk(),
    closeWithoutSaving: () => void closeNote(note),
    detach: () => {
      if (!note.listeners.delete(listener)) return;
      void note.saved.save();
      dropIfGone(note);
    },
  };
}

let listsAsked = 0;
let listShown = 0;

/// Refresh the tab list from disk via Tauri. Resolves the active tab id if
/// the previous one was deleted externally.
export async function reloadTabsFromBackend(): Promise<void> {
  const asked = (listsAsked += 1);
  try {
    let tabs = await invoke<ScratchTab[]>("scratchpad_list_tabs");
    // Answers can cross: an older list would bring back a folder that has changed since.
    if (asked < listShown) return;
    listShown = asked;
    const orphaned: Note[] = [];
    for (const note of notes.values()) {
      const listed = tabs.find((t) => t.tab_id === note.tabId);
      if (listed) note.tab = listed;
      else if (isNotePending(note) && note.tab) orphaned.push(note);
    }
    for (const note of orphaned.sort((a, b) => a.tab!.position - b.tab!.position)) {
      tabs = insertTab(tabs, note.tab!);
    }
    appStore.set(scratchpadTabsAtom, tabs);
    const currentActive = appStore.get(scratchpadActiveTabIdAtom);
    const stillExists = currentActive && tabs.some((t) => t.tab_id === currentActive);
    if (!stillExists) {
      appStore.set(scratchpadActiveTabIdAtom, tabs[0]?.tab_id ?? null);
    }
    for (const note of [...notes.values()]) dropIfGone(note);
    for (const note of orphaned) void note.saved.diskChanged();
  } catch (err) {
    console.error("[scratchpad] list failed:", err);
  }
}

/// Create a new tab on disk and make it active. Returns the new tab_id.
export async function createNewScratchTab(): Promise<string | null> {
  try {
    const tabId = await invoke<string>("scratchpad_create_tab");
    await reloadTabsFromBackend();
    appStore.set(scratchpadActiveTabIdAtom, tabId);
    return tabId;
  } catch (err) {
    pushToast("error", `Failed to create scratchpad tab: ${err}`);
    return null;
  }
}

let creatingFirst = false;

/// Asks the store, because a render can still hold the empty list that led to the last create.
export async function ensureOneNote(): Promise<void> {
  if (creatingFirst || appStore.get(scratchpadTabsAtom).length > 0) return;
  creatingFirst = true;
  try {
    await createNewScratchTab();
  } finally {
    creatingFirst = false;
  }
}

function forgetTab(tabId: string): void {
  const tabs = appStore
    .get(scratchpadTabsAtom)
    .filter((t) => t.tab_id !== tabId)
    .map((t, position) => ({ ...t, position }));
  appStore.set(scratchpadTabsAtom, tabs);
  if (appStore.get(scratchpadActiveTabIdAtom) === tabId) {
    appStore.set(scratchpadActiveTabIdAtom, tabs[0]?.tab_id ?? null);
  }
}

/// Moves the file to the trash. The note is dropped only once that worked.
async function trashTab(tabId: string): Promise<void> {
  try {
    await invoke("scratchpad_close_tab", { tabId });
    const note = notes.get(tabId);
    if (note) drop(note);
    forgetTab(tabId);
    appStore.set(closedScratchTabsAtom, (prev) => pushBounded(prev, tabId, CLOSED_SCRATCH_TABS_MAX));
    await reloadTabsFromBackend();
  } catch (err) {
    pushToast("error", `Failed to close scratchpad tab: ${err}`);
  }
}

async function closeNote(note: Note): Promise<void> {
  if (note.closing) return;
  note.closing = true;
  await trashTab(note.tabId);
  note.closing = false;
}

/// Soft-delete a tab (moves to .trash/). Adjusts active tab if needed.
/// Pushes the tab_id onto the closed-stack so Ctrl+Shift+T can restore it.
export async function closeScratchTab(tabId: string): Promise<void> {
  const note = notes.get(tabId);
  if (!note) return trashTab(tabId);
  if (note.closing) return;
  note.closing = true;
  try {
    if (await note.saved.save()) {
      // Not dropped here: text typed while the file moves must keep its place.
      await invoke("scratchpad_close_tab", { tabId });
      appStore.set(closedScratchTabsAtom, (prev) => pushBounded(prev, tabId, CLOSED_SCRATCH_TABS_MAX));
      await reloadTabsFromBackend();
      return;
    }
    note.closeRefused = true;
    appStore.set(scratchpadActiveTabIdAtom, tabId);
    appStore.set(scratchpadFocusSignalAtom, (n) => n + 1);
    publish(note);
  } catch (err) {
    pushToast("error", `Failed to close scratchpad tab: ${err}`);
  } finally {
    note.closing = false;
  }
}

/// Restore the most recently soft-deleted tab. No-op if the stack is empty
/// or if the trash file is gone. Returns the restored tab_id.
export async function restoreLastClosedScratchTab(): Promise<string | null> {
  const stack = appStore.get(closedScratchTabsAtom);
  if (stack.length === 0) return null;
  const tabId = stack[stack.length - 1];
  appStore.set(closedScratchTabsAtom, (prev) => prev.slice(0, -1));
  try {
    const ok = await invoke<boolean>("scratchpad_restore_tab", { tabId });
    if (!ok) return null;
    await reloadTabsFromBackend();
    appStore.set(scratchpadActiveTabIdAtom, tabId);
    return tabId;
  } catch (err) {
    pushToast("error", `Failed to restore scratchpad tab: ${err}`);
    return null;
  }
}

/// Cycle to the next/previous tab. Wraps around. No-op with <2 tabs.
export function cycleScratchTab(direction: 1 | -1): void {
  const tabs = appStore.get(scratchpadTabsAtom);
  if (tabs.length < 2) return;
  const activeId = appStore.get(scratchpadActiveTabIdAtom);
  const idx = Math.max(0, tabs.findIndex((t) => t.tab_id === activeId));
  const nextIdx = (idx + direction + tabs.length) % tabs.length;
  appStore.set(scratchpadActiveTabIdAtom, tabs[nextIdx].tab_id);
}

/// Read a tab's content from disk unless its note is already held.
export async function loadTabContentIfNeeded(tabId: string): Promise<void> {
  await noteOf(tabId).saved.open();
}

/// Adds a line to the current text of a note, unsaved text included, and saves it.
export async function appendLineToNote(tabId: string, line: string): Promise<void> {
  const held = notes.get(tabId)?.saved.record != null;
  const note = noteOf(tabId);
  await (held ? note.saved.diskChanged() : note.saved.open());
  const record = note.saved.record;
  if (!record || !isListed(tabId)) {
    throw new Error(note.saved.loadError ?? "the note no longer exists");
  }
  const sep = record.text.length > 0 && !record.text.endsWith("\n") ? "\n" : "";
  note.saved.edit(`${record.text}${sep}${line}\n`);
  await note.saved.save();
}

export function hasPendingNoteWork(): boolean {
  return [...notes.values()].some(isNotePending);
}

async function saveNotes(targets: Note[]): Promise<void> {
  let limit: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    Promise.all(targets.map((note) => note.saved.save())),
    new Promise<void>((resolve) => {
      limit = setTimeout(resolve, SAVE_LIMIT_MS);
    }),
  ]);
  clearTimeout(limit);
}

/// Saves every note into the current folder before `change` moves to another one. Answers `false`,
/// with nothing changed, when a note keeps unsaved text.
export async function changeScratchpadFolder(change: () => Promise<string>): Promise<boolean> {
  await saveNotes([...notes.values()].filter(isNotePending));
  if (hasPendingNoteWork()) {
    pushToast("error", UNSAVED_REFUSAL);
    return false;
  }
  appStore.set(scratchpadPathAtom, await change());
  for (const note of [...notes.values()]) {
    if (note.listeners.size === 0 && !isNotePending(note)) drop(note);
  }
  await reloadTabsFromBackend();
  for (const note of notes.values()) {
    if (isListed(note.tabId)) void note.saved.diskChanged();
  }
  return true;
}

const needsCopy = (note: Note) => isNotePending(note) && note.exitCopy !== note.saved.record?.text;

async function copyForExit(targets: Note[]): Promise<void> {
  await saveNotes(targets);
  const folder = appStore.get(scratchpadPathAtom);
  const copies = targets.filter(needsCopy).map(async (note) => {
    const record = note.saved.record!;
    await writeRecoveryCopy(
      { sessionId: "scratchpad", path: `${folder}/scratch-${note.tabId}.md`, content: diskContent(record) },
      false,
    );
    note.exitCopy = record.text;
  });
  for (const result of await Promise.allSettled(copies)) {
    if (result.status === "rejected") console.error("[scratchpad] recovery copy failed at exit:", result.reason);
  }
}

registerNoteWork({
  flushForExit: () => {
    const targets = [...notes.values()].filter(needsCopy);
    if (targets.length === 0) return null;
    return copyForExit(targets).catch((err: unknown) => console.error("[scratchpad] exit flush failed:", err));
  },
  clearExitMarks: () => {
    for (const note of notes.values()) note.exitCopy = null;
  },
});

/// Load persisted geometry + opacity from SQLite (via Tauri). Falls back to
/// defaults if no row exists. Clamps geometry to the current viewport so a
/// disconnected monitor cannot leave the panel unreachable.
export async function loadScratchpadGeometry(): Promise<void> {
  try {
    const row = await invoke<{ geometry_json: string; opacity: number } | null>(
      "scratchpad_get_geometry",
      { panelId: SCRATCHPAD_PANEL_ID },
    );
    if (row) {
      try {
        const parsed = JSON.parse(row.geometry_json) as FloatingGeometry;
        appStore.set(scratchpadGeometryAtom, clampGeometryToViewport(parsed));
      } catch {
        appStore.set(scratchpadGeometryAtom, DEFAULT_GEOMETRY);
      }
      appStore.set(scratchpadOpacityAtom, row.opacity);
    }
  } catch (err) {
    console.error("[scratchpad] geometry load failed:", err);
  }
}

/// Persist current geometry + opacity to SQLite.
export async function saveScratchpadGeometry(geometry: FloatingGeometry, opacity: number): Promise<void> {
  try {
    await invoke("scratchpad_set_geometry", {
      panelId: SCRATCHPAD_PANEL_ID,
      geometryJson: JSON.stringify(geometry),
      opacity,
    });
  } catch (err) {
    console.error("[scratchpad] geometry save failed:", err);
  }
}

/// Clamp a geometry to the current viewport. Used on load and on
/// path-restore. If the persisted coords would push the panel partially or
/// fully off-screen (multi-monitor disconnect, scaling change), reset to
/// centered defaults.
///
/// WebKitGTK reports innerWidth/innerHeight as 0 during startup; the old
/// `vw - margin*2` math then produced NEGATIVE width/height that a later
/// move-drag persisted — CSS ignores negative dimensions, so the panel
/// silently fell back to content-sizing (a different size per task). Both
/// the viewport read and the persisted values are floored/validated here.
export function clampGeometryToViewport(g: FloatingGeometry): FloatingGeometry {
  const winW = typeof window === "undefined" ? 0 : window.innerWidth;
  const winH = typeof window === "undefined" ? 0 : window.innerHeight;
  const vw = winW >= 320 ? winW : 1280;
  const vh = winH >= 240 ? winH : 800;
  const minMargin = 24;
  const invalid =
    !Number.isFinite(g.x) ||
    !Number.isFinite(g.y) ||
    !Number.isFinite(g.width) ||
    !Number.isFinite(g.height) ||
    g.width < 120 ||
    g.height < 80;
  const tooWide = g.width > vw - minMargin * 2;
  const tooTall = g.height > vh - minMargin * 2;
  if (invalid || tooWide || tooTall || g.x < 0 || g.y < 0 || g.x + 64 > vw || g.y + 32 > vh) {
    const w = Math.max(320, Math.min(DEFAULT_GEOMETRY.width, vw - minMargin * 2));
    const h = Math.max(240, Math.min(DEFAULT_GEOMETRY.height, vh - minMargin * 2));
    return {
      x: Math.max(minMargin, Math.floor((vw - w) / 2)),
      y: Math.max(minMargin, Math.floor((vh - h) / 3)),
      width: w,
      height: h,
    };
  }
  return g;
}

/// Bootstrap: load tabs + geometry + path; subscribe to backend events.
/// Returns an unsubscribe function for HMR cleanup. Idempotent — calling it
/// again replaces the previous listeners.
let unsubscribers: Array<() => void> = [];

export async function bootstrapScratchpad(): Promise<void> {
  for (const u of unsubscribers) {
    try { u(); } catch {}
  }
  unsubscribers = [];

  try {
    const path = await invoke<string>("scratchpad_get_path");
    appStore.set(scratchpadPathAtom, path);
  } catch (err) {
    console.error("[scratchpad] get_path failed:", err);
  }

  await loadScratchpadGeometry();
  await reloadTabsFromBackend();

  const offChanged = await listen<{ tab_id: string; hash_hex: string }>(
    "scratchpad:tab-changed",
    async (event) => {
      await notes.get(event.payload.tab_id)?.saved.diskChanged();
    },
  );
  unsubscribers.push(offChanged);

  const offDeleted = await listen<{ tab_id: string }>(
    "scratchpad:tab-deleted",
    async (event) => {
      // The file may be there again, so a held note reads it before anything is dropped.
      const note = notes.get(event.payload.tab_id);
      if (note?.saved.record) await note.saved.diskChanged();
      else await reloadTabsFromBackend();
    },
  );
  unsubscribers.push(offDeleted);

  const offDirMissing = await listen("scratchpad:dir-missing", async () => {
    pushToast("info", "Scratchpad directory was removed externally — recreating.");
    try {
      const currentPath = appStore.get(scratchpadPathAtom);
      if (currentPath) {
        await invoke("scratchpad_set_path", { newPath: currentPath });
        await reloadTabsFromBackend();
      }
    } catch (err) {
      pushToast("error", `Failed to recreate scratchpad dir: ${err}`);
    }
  });
  unsubscribers.push(offDirMissing);
}
