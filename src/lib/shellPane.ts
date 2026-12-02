export interface ShellKeyEvent {
  key: string;
  code: string;
  altKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

export function freeShellKey(_shellId: string): string {
  return "";
}

export function parseFreeShellKey(_termId: string): string | null {
  return null;
}

export function freeShellSpawnArgs(
  _shellId: string,
  _grid: { cols: number; rows: number },
): Record<string, unknown> {
  return {};
}

export function isShellAssigned(_assignedKeys: Iterable<string>, _shellId: string): boolean {
  return false;
}

export function isOpenShellPaneKey(_e: ShellKeyEvent): boolean {
  return false;
}
