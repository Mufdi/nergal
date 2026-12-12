import { atom } from "jotai";
import type { Atom } from "jotai";

export const terminalTitlesAtom = atom<Record<string, string>>({});

export function terminalTitleAtomFor(_sessionId: string): Atom<string | null> {
  return atom<string | null>(null);
}

export function setTerminalTitle(_sessionId: string, _title: string | null): void {}

export function clearTerminalTitle(_sessionId: string): void {}

export function programTitleTarget(_entryKey: string): string | null {
  return null;
}
