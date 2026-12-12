import { atom, createStore, type Atom, type PrimitiveAtom } from "jotai";
import type { TerminalProgressPayload, TerminalProgressState } from "@/lib/types";
import { sessionScopedMapAtom } from "./sessionScope";

type Store = ReturnType<typeof createStore>;

export const PROGRESS_TTL_MS = 15_000;

export interface ProgressEntry {
  state: TerminalProgressState;
  value: number | null;
  ptyId: string;
  updatedAt: number;
}

export type ProgressBucket = Record<string, ProgressEntry>;
export type TerminalProgressRecord = Record<string, ProgressBucket>;

export const terminalProgressAtom: PrimitiveAtom<TerminalProgressRecord> =
  sessionScopedMapAtom<ProgressBucket>({});

export function applyTerminalProgress(
  prev: TerminalProgressRecord,
  _payload: TerminalProgressPayload,
  _now: number,
  _ownerLive: boolean,
): TerminalProgressRecord {
  return prev;
}

export function rowProgress(_record: TerminalProgressRecord, _ownerId: string): ProgressEntry | null {
  return null;
}

export function progressExpired(_updatedAt: number, _now: number): boolean {
  return false;
}

export function handleTerminalProgress(
  _store: Store,
  _payload: TerminalProgressPayload,
  _now: number = Date.now(),
): void {}

export function rowProgressAtomFor(_owner: string): Atom<ProgressEntry | null> {
  return atom<ProgressEntry | null>(null);
}
