import { appStore } from "./jotaiStore";
import { setDirtyAction, tabStateMapAtom } from "./rightPanel";
import { workspacesAtom } from "./workspace";
import { onSessionPruned } from "./sessionScope";
import {
  addFailedCopies,
  announceRecovered,
  dropFailedCopy,
  failedCopies,
  hasFailedCopies,
  writeRecoveryCopy,
  type RecoveryItem,
} from "./fileRecovery";
import { invoke } from "@/lib/tauri";
import { registerFileWork } from "@/lib/fileWork";
import {
  diskContent,
  editRecord,
  endSave,
  isDirty,
  isPending,
  keepMineWrite,
  loadRecord,
  nextWrite,
  startSave,
  type FileRecord,
  type SaveOutcome,
  type SaveWrite,
} from "@/lib/fileAutosaveRules";

const SAVE_DELAY_MS = 1_000;
const SAVE_LIMIT_MS = 2_000;

export interface FileTarget {
  /// Session whose tab bar holds the tab.
  owner: string;
  tabId: string;
  /// Session whose file the tab reads and writes.
  sessionId: string;
  path: string;
}

export interface FileViewState {
  record: FileRecord | null;
  loadError: string | null;
}

export interface FileHandle {
  text: () => string;
  edit: (text: string) => void;
  /// Resolves true once nothing is left to save.
  save: () => Promise<boolean>;
  keepMine: () => void;
  loadDisk: () => void;
  detach: () => void;
}

interface Entry {
  key: string;
  target: FileTarget;
  record: FileRecord;
  /// Bumped by every edit, save and read, so that a late read cannot replace newer text.
  revision: number;
  running: Promise<void> | null;
  timer: ReturnType<typeof setTimeout> | null;
  listener: ((state: FileViewState) => void) | null;
  /// Text that the current exit already copied.
  exitCopy: string | null;
}

// An entry is replaced, never reused, after a discard: a late answer compares by identity.
const entries = new Map<string, Entry>();
const copiesInFlight = new Set<Promise<void>>();
let exiting: Promise<void> | null = null;
/// From the exit flush until the app is gone or the restart is known to have failed.
let exitRunning = false;

const keyOf = (owner: string, tabId: string) => JSON.stringify([owner, tabId]);
const isLive = (entry: Entry) => entries.get(entry.key) === entry;

async function readFile(sessionId: string, path: string): Promise<{ raw: string; target: string | null }> {
  // Before the read, so that a link swapped in between counts as a change at save time.
  const target = await invoke<string>("file_save_target", { sessionId, path }).catch(() => null);
  const raw = await invoke<string>("read_file_content", { sessionId, path });
  return { raw, target };
}

function clearTimer(entry: Entry): void {
  if (entry.timer === null) return;
  clearTimeout(entry.timer);
  entry.timer = null;
}

function drop(entry: Entry): void {
  clearTimer(entry);
  if (isLive(entry)) entries.delete(entry.key);
}

function markTab(entry: Entry): void {
  const { owner, tabId } = entry.target;
  const tab = appStore.get(tabStateMapAtom)[owner]?.tabs.find((t) => t.id === tabId);
  const dirty = isDirty(entry.record);
  if (tab && tab.dirty !== dirty) appStore.set(setDirtyAction, { tabId, dirty, sessionId: owner });
}

function commit(entry: Entry, record: FileRecord): void {
  entry.record = record;
  if (!isLive(entry)) return;
  markTab(entry);
  entry.listener?.({ record, loadError: null });
  if (!entry.listener && !isPending(record)) drop(entry);
}

function save(entry: Entry, write: SaveWrite | null = nextWrite(entry.record)): void {
  if (!isLive(entry)) return;
  clearTimer(entry);
  if (!write) return;
  entry.revision += 1;
  const { sessionId, path, target } = entry.record;
  const ended = (outcome: SaveOutcome) => {
    entry.running = null;
    if (!isLive(entry)) return;
    commit(entry, endSave(entry.record, write, outcome));
    // A failed save waits for the next change, Ctrl+S or hide; a pending timer means the user is still typing.
    if (entry.record.error === null && entry.timer === null) save(entry);
  };
  entry.running = invoke<SaveOutcome>("save_file_if_unchanged", { sessionId, path, target, ...write }).then(
    ended,
    (err: unknown) => ended({ status: "failed", error: String(err) }),
  );
  commit(entry, startSave(entry.record));
}

function schedule(entry: Entry): void {
  clearTimer(entry);
  entry.timer = setTimeout(() => {
    entry.timer = null;
    save(entry);
  }, SAVE_DELAY_MS);
}

async function drain(entry: Entry): Promise<void> {
  save(entry);
  while (entry.running) await entry.running;
}

function refresh(entry: Entry): void {
  const revision = ++entry.revision;
  const { sessionId, path } = entry.record;
  readFile(sessionId, path)
    .then(({ raw, target }) => {
      if (!isLive(entry) || entry.revision !== revision || isPending(entry.record)) return;
      if (raw !== entry.record.disk) commit(entry, loadRecord(sessionId, path, raw, target));
    })
    .catch((err: unknown) => console.warn("[autosave] refresh failed:", err));
}

function loadDisk(entry: Entry): void {
  if (entry.record.saving) return;
  const revision = ++entry.revision;
  const { sessionId, path } = entry.record;
  const stillWanted = () => isLive(entry) && !entry.record.saving && entry.record.conflict !== null;
  readFile(sessionId, path).then(
    ({ raw, target }) => {
      if (stillWanted()) commit(entry, loadRecord(sessionId, path, raw, target));
    },
    (err: unknown) => {
      if (stillWanted() && entry.revision === revision) commit(entry, { ...entry.record, loadDiskError: String(err) });
    },
  );
}

export function attachFile(target: FileTarget, listener: (state: FileViewState) => void): FileHandle {
  const key = keyOf(target.owner, target.tabId);
  let entry: Entry | null = null;
  let detached = false;

  const adopt = (found: Entry) => {
    entry = found;
    found.listener = listener;
    commit(found, found.record);
  };

  const held = entries.get(key);
  if (held && held.record.sessionId === target.sessionId && held.record.path === target.path) {
    adopt(held);
  } else {
    if (held) drop(held);
    readFile(target.sessionId, target.path).then(
      (read) => {
        if (detached) return;
        const fresh: Entry = {
          key,
          target,
          record: loadRecord(target.sessionId, target.path, read.raw, read.target),
          revision: 0,
          running: null,
          timer: null,
          listener: null,
          exitCopy: null,
        };
        entries.set(key, fresh);
        adopt(fresh);
      },
      (err: unknown) => {
        if (!detached) listener({ record: null, loadError: String(err) });
      },
    );
  }

  return {
    text: () => entry?.record.text ?? "",
    edit: (text) => {
      if (!entry || !isLive(entry) || text === entry.record.text) return;
      entry.revision += 1;
      schedule(entry);
      commit(entry, editRecord(entry.record, text));
    },
    save: async () => {
      if (!entry) return false;
      await drain(entry);
      return !isPending(entry.record);
    },
    keepMine: () => {
      if (entry) save(entry, keepMineWrite(entry.record));
    },
    loadDisk: () => {
      if (entry) loadDisk(entry);
    },
    detach: () => {
      detached = true;
      if (!entry || entry.listener !== listener) return;
      entry.listener = null;
      save(entry);
      if (!isPending(entry.record)) drop(entry);
    },
  };
}

function absolutePath(sessionId: string, path: string): string {
  const relative = path.replace(/^\.\//, "");
  if (relative.startsWith("/")) return relative;
  for (const ws of appStore.get(workspacesAtom)) {
    const session = ws.sessions.find((s) => s.id === sessionId);
    if (session) return `${session.worktree_path ?? ws.repo_path}/${relative}`;
  }
  return relative;
}

export function noteFileModified(path: string): void {
  for (const entry of entries.values()) {
    const { sessionId, path: held } = entry.record;
    if (!entry.listener || isPending(entry.record)) continue;
    if (absolutePath(sessionId, held) === absolutePath(sessionId, path)) refresh(entry);
  }
}

export function hasPendingFileWork(): boolean {
  if (copiesInFlight.size > 0 || hasFailedCopies()) return true;
  return [...entries.values()].some((entry) => isPending(entry.record));
}

export function hasUnsavedFile(owner: string, tabId: string): boolean {
  const entry = entries.get(keyOf(owner, tabId));
  return entry !== undefined && isPending(entry.record);
}

export async function saveFile(owner: string, tabId: string): Promise<void> {
  const entry = entries.get(keyOf(owner, tabId));
  if (entry) await settle([entry]);
}

export function discardFile(owner: string, tabId: string): void {
  const entry = entries.get(keyOf(owner, tabId));
  if (entry) drop(entry);
}

async function settle(targets: Entry[]): Promise<void> {
  let limit: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    Promise.all(targets.map(drain)),
    new Promise<void>((resolve) => {
      limit = setTimeout(resolve, SAVE_LIMIT_MS);
    }),
  ]);
  clearTimeout(limit);
}

const needsCopy = (entry: Entry) => isPending(entry.record) && entry.exitCopy !== entry.record.text;

const itemOf = (record: FileRecord): RecoveryItem => ({
  sessionId: record.sessionId,
  path: record.path,
  content: diskContent(record),
});

async function copyForPrune(targets: Entry[]): Promise<void> {
  await settle(targets);
  const saved: string[] = [];
  const lost: [string, RecoveryItem][] = [];
  await Promise.all(
    targets
      .filter((entry) => isLive(entry) && needsCopy(entry))
      .map(async (entry) => {
        const item = itemOf(entry.record);
        // A toast would die with the app; an unannounced copy is shown by the next launch.
        const announced = !exitRunning;
        try {
          await writeRecoveryCopy(item, announced);
          dropFailedCopy(entry.key);
          if (announced) saved.push(item.path);
        } catch (err) {
          console.error("[recovery] copy failed:", err);
          lost.push([entry.key, item]);
        }
      }),
  );
  announceRecovered(saved);
  addFailedCopies(lost);
}

function copyBeforePrune(sessionIds: string[]): Promise<void> | null {
  const targets = [...entries.values()].filter((e) => sessionIds.includes(e.target.owner) && needsCopy(e));
  if (targets.length === 0) return null;
  // The exit marks what it copies; waiting for it keeps one copy per text.
  if (exiting) return exiting.then(() => copyBeforePrune(sessionIds) ?? undefined);
  const run = copyForPrune(targets).catch((err: unknown) => console.error("[recovery] copy failed:", err));
  copiesInFlight.add(run);
  void run.then(() => copiesInFlight.delete(run));
  return run;
}

async function copyForExit(): Promise<void> {
  const targets = [...entries.values()].filter(needsCopy);
  await Promise.all([settle(targets), ...copiesInFlight]);
  const copies = targets
    .filter((entry) => isLive(entry) && needsCopy(entry))
    .map(async (entry) => {
      const text = entry.record.text;
      await writeRecoveryCopy(itemOf(entry.record), false);
      entry.exitCopy = text;
    });
  const retries = failedCopies().map(async ([key, item]) => {
    await writeRecoveryCopy(item, false);
    dropFailedCopy(key);
  });
  for (const result of await Promise.allSettled([...copies, ...retries])) {
    if (result.status === "rejected") console.error("[recovery] copy failed at exit:", result.reason);
  }
}

function saveSession(sessionId: string): Promise<void> | null {
  const targets = [...entries.values()].filter((e) => e.target.owner === sessionId && isPending(e.record));
  return targets.length === 0 ? null : settle(targets);
}

function flushForExit(): Promise<void> | null {
  exitRunning = true;
  if (!hasPendingFileWork()) return null;
  exiting = copyForExit()
    .catch((err: unknown) => console.error("[recovery] exit flush failed:", err))
    .finally(() => {
      exiting = null;
    });
  return exiting;
}

function clearExitMarks(): void {
  exitRunning = false;
  for (const entry of entries.values()) entry.exitCopy = null;
}

registerFileWork({ flushForExit, copyBeforePrune, saveSession, clearExitMarks });

onSessionPruned((sessionId) => {
  for (const entry of [...entries.values()]) {
    if (entry.target.owner === sessionId) drop(entry);
  }
});
