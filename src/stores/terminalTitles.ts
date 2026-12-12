import { atom } from "jotai";
import type { Atom } from "jotai";
import { selectAtom } from "jotai/utils";
import { appStore } from "./jotaiStore";

export const terminalTitlesAtom = atom<Record<string, string>>({});

const titleAtoms = new Map<string, Atom<string | null>>();

export function terminalTitleAtomFor(sessionId: string): Atom<string | null> {
  let derived = titleAtoms.get(sessionId);
  if (!derived) {
    derived = selectAtom(terminalTitlesAtom, (titles) => titles[sessionId] ?? null);
    titleAtoms.set(sessionId, derived);
  }
  return derived;
}

export function setTerminalTitle(sessionId: string, title: string | null): void {
  const current = appStore.get(terminalTitlesAtom);
  if (title === null) {
    if (!(sessionId in current)) return;
    const { [sessionId]: _removed, ...rest } = current;
    appStore.set(terminalTitlesAtom, rest);
    return;
  }
  if (current[sessionId] === title) return;
  appStore.set(terminalTitlesAtom, { ...current, [sessionId]: title });
}

export function clearTerminalTitle(sessionId: string): void {
  setTerminalTitle(sessionId, null);
  titleAtoms.delete(sessionId);
}

export function programTitleTarget(entryKey: string): string | null {
  return entryKey.includes("::") ? null : entryKey;
}
