/// Lets the exit and prune paths reach the file autosave store without importing it, which would
/// pull the whole panel store graph into them.
export interface FileWork {
  /// `null` when there is nothing to do, so that callers keep their synchronous timing.
  flushForExit: () => Promise<void> | null;
  copyBeforePrune: (sessionIds: string[]) => Promise<void> | null;
  saveSession: (sessionId: string) => Promise<void> | null;
  clearExitMarks: () => void;
}

/// The scratchpad's share of the exit flush, registered the same way.
export type NoteWork = Pick<FileWork, "flushForExit" | "clearExitMarks">;

let registered: FileWork | null = null;
let noteWork: NoteWork | null = null;

export function registerNoteWork(work: NoteWork): void {
  noteWork = work;
}

export function registerFileWork(work: FileWork): void {
  registered = work;
}

export function flushFilesForExit(): Promise<void> | null {
  const files = registered?.flushForExit() ?? null;
  const notes = noteWork?.flushForExit() ?? null;
  if (files && notes) return Promise.all([files, notes]).then(() => {});
  return files ?? notes;
}

export function copyFilesBeforePrune(sessionIds: string[]): Promise<void> | null {
  return registered?.copyBeforePrune(sessionIds) ?? null;
}

export function saveSessionFiles(sessionId: string): Promise<void> | null {
  return registered?.saveSession(sessionId) ?? null;
}

export function clearFileExitMarks(): void {
  registered?.clearExitMarks();
  noteWork?.clearExitMarks();
}
