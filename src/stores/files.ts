import { atom } from "jotai";
import { activeSessionIdAtom } from "./workspace";
import { invoke } from "@/lib/tauri";
import { isSessionClosed, onSessionPruned, sessionScopedMapAtom } from "./sessionScope";

export interface ModifiedFile {
  path: string;
  tool: string;
  timestamp: number;
  /// Only a file that git listed once can leave the list when git stops listing it: an edit can also
  /// touch a file outside the repository or an ignored one.
  seenInGit?: boolean;
}

// Map of session_id -> modified files (deduped by path, keeps latest)
export const fileMapAtom = sessionScopedMapAtom<ModifiedFile[]>();

/// Grows after each tool that can change files without naming them, such as a shell command.
export const worktreeRevisionMapAtom = sessionScopedMapAtom<number>();

export const activeSessionFilesAtom = atom<ModifiedFile[]>((get) => {
  const id = get(activeSessionIdAtom);
  if (!id) return [];
  const map = get(fileMapAtom);
  return map[id] ?? [];
});

interface ChangedFile {
  path: string;
  status: string;
}

const reads = new Map<string, { again: boolean; done: Promise<void> }>();

const readSessionFilesAtom = atom(null, async (_get, set, sessionId: string) => {
  const askedAt = Date.now();
  let files: ChangedFile[] | undefined;
  try {
    files = await invoke<ChangedFile[]>("get_session_changed_files", { sessionId });
  } catch {
    return;
  }
  if (!files || isSessionClosed(sessionId)) return;
  const listed = new Map(files.map((f) => [f.path, f]));

  set(fileMapAtom, (prev) => {
    const existing = prev[sessionId] ?? [];
    const known = new Set(existing.map((f) => f.path));
    const kept = existing
      .filter((f) => listed.has(f.path) || !f.seenInGit || f.timestamp >= askedAt)
      .map((f) => (listed.has(f.path) && !f.seenInGit ? { ...f, seenInGit: true } : f));
    const added = [...listed.values()]
      .filter((f) => !known.has(f.path))
      .map((f) => ({ path: f.path, tool: f.status, timestamp: askedAt, seenInGit: true }));
    const same = added.length === 0 && kept.length === existing.length && kept.every((f, i) => f === existing[i]);
    return same ? prev : { ...prev, [sessionId]: [...kept, ...added] };
  });
});

/// Brings the list of a session in line with `git status`. One read runs at a time, and a call
/// during it asks for one more: in a slow repository every tool would add a process otherwise.
export const loadSessionFilesAtom = atom(null, (_get, set, sessionId: string): Promise<void> => {
  const running = reads.get(sessionId);
  if (running) {
    running.again = true;
    return running.done;
  }
  const read = { again: false, done: Promise.resolve() };
  reads.set(sessionId, read);
  read.done = (async () => {
    do {
      read.again = false;
      await set(readSessionFilesAtom, sessionId);
    } while (read.again && !isSessionClosed(sessionId));
    reads.delete(sessionId);
  })();
  return read.done;
});

const LOAD_DELAY_MS = 300;
const pendingLoads = new Map<string, ReturnType<typeof setTimeout>>();

function cancelLoad(sessionId: string): void {
  clearTimeout(pendingLoads.get(sessionId));
  pendingLoads.delete(sessionId);
}

onSessionPruned(cancelLoad);

/// One read for a burst of tools.
export const scheduleSessionFilesAtom = atom(null, (_get, set, sessionId: string) => {
  cancelLoad(sessionId);
  pendingLoads.set(
    sessionId,
    setTimeout(() => {
      pendingLoads.delete(sessionId);
      void set(loadSessionFilesAtom, sessionId);
    }, LOAD_DELAY_MS),
  );
});
