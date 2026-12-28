/// Lets the exit and prune paths reach the file autosave store without importing it, which would
/// pull the whole panel store graph into them.
export interface FileWork {
  /// `null` when there is nothing to do, so that callers keep their synchronous timing.
  flushForExit: () => Promise<void> | null;
  copyBeforePrune: (sessionIds: string[]) => Promise<void> | null;
  saveSession: (sessionId: string) => Promise<void> | null;
  clearExitMarks: () => void;
}

/// A note store's share of the exit flush, registered the same way.
export type NoteWork = Pick<FileWork, "flushForExit" | "clearExitMarks">;

let registered: FileWork | null = null;
const noteWork: NoteWork[] = [];

export function registerNoteWork(work: NoteWork): void {
  noteWork.push(work);
}

export function registerFileWork(work: FileWork): void {
  registered = work;
}

export function flushFilesForExit(): Promise<void> | null {
  const files = registered?.flushForExit() ?? null;
  const work = [files, ...noteWork.map((note) => note.flushForExit())].filter((flush) => flush !== null);
  if (work.length === 0) return null;
  return work.length === 1 ? work[0] : Promise.all(work).then(() => {});
}

export function copyFilesBeforePrune(sessionIds: string[]): Promise<void> | null {
  return registered?.copyBeforePrune(sessionIds) ?? null;
}

export function saveSessionFiles(sessionId: string): Promise<void> | null {
  return registered?.saveSession(sessionId) ?? null;
}

export function clearFileExitMarks(): void {
  registered?.clearExitMarks();
  for (const note of noteWork) note.clearExitMarks();
}
