export interface ShellKeyEvent {
  key: string;
  code: string;
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

export const FREE_SHELL_OWNER = "free";
const KEY_SEPARATOR = "::";

export function freeShellKey(shellId: string): string {
  return `${FREE_SHELL_OWNER}${KEY_SEPARATOR}${shellId}`;
}

export function auxTermKey(sessionId: string, shellId: string): string {
  return `${sessionId}${KEY_SEPARATOR}${shellId}`;
}

export function parseFreeShellKey(termId: string): string | null {
  const prefix = `${FREE_SHELL_OWNER}${KEY_SEPARATOR}`;
  return termId.startsWith(prefix) ? termId.slice(prefix.length) : null;
}

export function freeShellSpawnArgs(
  shellId: string,
  grid: { cols: number; rows: number },
): Record<string, unknown> {
  return {
    sessionId: FREE_SHELL_OWNER,
    shellId,
    cwd: null,
    shellCwd: "~",
    baseDir: null,
    command: null,
    autorun: false,
    cols: grid.cols,
    rows: grid.rows,
  };
}

export function isShellAssigned(assignedKeys: Iterable<string>, shellId: string): boolean {
  const key = freeShellKey(shellId);
  for (const assigned of assignedKeys) if (assigned === key) return true;
  return false;
}

/// AltGr reports as neither altKey nor ctrlKey on Linux (or as Ctrl+Alt on
/// some layouts), so requiring a real Alt without Ctrl keeps a typed `}` out.
export function isOpenShellPaneKey(e: ShellKeyEvent): boolean {
  if (!e.altKey || e.ctrlKey || e.metaKey) return false;
  return e.key === "}" || (e.shiftKey && e.code === "BracketRight");
}
