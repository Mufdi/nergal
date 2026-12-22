/// Lets the exit and prune paths reach the file autosave store without importing it, which would
/// pull the whole panel store graph into them.
export interface FileWork {
  /// `null` when there is nothing to do, so that callers keep their synchronous timing.
  flushForExit: () => Promise<void> | null;
  copyBeforePrune: (sessionIds: string[]) => Promise<void> | null;
  saveSession: (sessionId: string) => Promise<void> | null;
  clearExitMarks: () => void;
}

let registered: FileWork | null = null;

export function registerFileWork(work: FileWork): void {
  registered = work;
}

export function flushFilesForExit(): Promise<void> | null {
  return registered?.flushForExit() ?? null;
}

export function copyFilesBeforePrune(sessionIds: string[]): Promise<void> | null {
  return registered?.copyBeforePrune(sessionIds) ?? null;
}

export function saveSessionFiles(sessionId: string): Promise<void> | null {
  return registered?.saveSession(sessionId) ?? null;
}

export function clearFileExitMarks(): void {
  registered?.clearExitMarks();
}
