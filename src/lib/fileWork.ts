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
export type NoteWork = Pick<FileWork, "flushForExit" | "clearExitMarks"> &
  Partial<Pick<FileWork, "copyBeforePrune" | "saveSession">>;

let registered: FileWork | null = null;
const noteWork: NoteWork[] = [];

export function registerNoteWork(work: NoteWork): void {
  noteWork.push(work);
}

export function registerFileWork(work: FileWork): void {
  registered = work;
}

/// `null` when no store has work, so that callers keep their synchronous timing.
function together(work: (Promise<void> | null | undefined)[]): Promise<void> | null {
  const running = work.filter((one) => one != null);
  if (running.length === 0) return null;
  return running.length === 1 ? running[0] : Promise.all(running).then(() => {});
}

export function flushFilesForExit(): Promise<void> | null {
  return together([registered?.flushForExit(), ...noteWork.map((note) => note.flushForExit())]);
}

export function copyFilesBeforePrune(sessionIds: string[]): Promise<void> | null {
  return together([registered?.copyBeforePrune(sessionIds), ...noteWork.map((note) => note.copyBeforePrune?.(sessionIds))]);
}

export function saveSessionFiles(sessionId: string): Promise<void> | null {
  return together([registered?.saveSession(sessionId), ...noteWork.map((note) => note.saveSession?.(sessionId))]);
}

export function clearFileExitMarks(): void {
  registered?.clearExitMarks();
  for (const note of noteWork) note.clearExitMarks();
}
