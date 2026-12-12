import { createStore, type Atom, type PrimitiveAtom } from "jotai";
import { selectAtom } from "jotai/utils";
import type { TerminalProgressPayload, TerminalProgressState } from "@/lib/types";
import { isSessionClosed, onSessionPruned, sessionScopedMapAtom } from "./sessionScope";

type Store = ReturnType<typeof createStore>;

export const PROGRESS_TTL_MS = 15_000;
const FREE_BUCKET = "free";

export interface ProgressEntry {
  state: TerminalProgressState;
  value: number | null;
  ptyId: string;
  updatedAt: number;
}

export type ProgressBucket = Record<string, ProgressEntry>;
export type TerminalProgressRecord = Record<string, ProgressBucket>;

const expiryTimers = new Map<string, ReturnType<typeof setTimeout>>();
const timerOwners = new Map<string, string>();

function cancelExpiry(termKey: string): void {
  const timer = expiryTimers.get(termKey);
  if (timer === undefined) return;
  clearTimeout(timer);
  expiryTimers.delete(termKey);
  timerOwners.delete(termKey);
}

export const terminalProgressAtom: PrimitiveAtom<TerminalProgressRecord> =
  sessionScopedMapAtom<ProgressBucket>({});

function withoutEntry(
  prev: TerminalProgressRecord,
  owner: string,
  termKey: string,
): TerminalProgressRecord {
  const bucket = prev[owner];
  if (!bucket || !(termKey in bucket)) return prev;
  const { [termKey]: _removed, ...rest } = bucket;
  if (Object.keys(rest).length > 0) return { ...prev, [owner]: rest };
  const { [owner]: _emptied, ...others } = prev;
  return others;
}

export function applyTerminalProgress(
  prev: TerminalProgressRecord,
  payload: TerminalProgressPayload,
  now: number,
  ownerLive: boolean,
): TerminalProgressRecord {
  const owner = payload.session_id ?? FREE_BUCKET;
  if (payload.state === null) {
    const stored = prev[owner]?.[payload.term_key];
    if (!stored || stored.ptyId !== payload.pty_id) return prev;
    return withoutEntry(prev, owner, payload.term_key);
  }
  if (!ownerLive) return prev;
  const entry: ProgressEntry = {
    state: payload.state,
    value: payload.value,
    ptyId: payload.pty_id,
    updatedAt: now,
  };
  return { ...prev, [owner]: { ...prev[owner], [payload.term_key]: entry } };
}

export function rowProgress(record: TerminalProgressRecord, ownerId: string): ProgressEntry | null {
  if (ownerId === FREE_BUCKET) return null;
  const bucket = record[ownerId];
  if (!bucket) return null;
  if (bucket[ownerId]) return bucket[ownerId];
  let newest: ProgressEntry | null = null;
  for (const entry of Object.values(bucket)) {
    if (!newest || entry.updatedAt > newest.updatedAt) newest = entry;
  }
  return newest;
}

export function progressExpired(updatedAt: number, now: number): boolean {
  return now - updatedAt >= PROGRESS_TTL_MS;
}

function scheduleExpiry(store: Store, owner: string, termKey: string, delay: number): void {
  cancelExpiry(termKey);
  timerOwners.set(termKey, owner);
  expiryTimers.set(
    termKey,
    setTimeout(() => {
      expiryTimers.delete(termKey);
      timerOwners.delete(termKey);
      const entry = store.get(terminalProgressAtom)[owner]?.[termKey];
      if (!entry) return;
      const now = Date.now();
      if (!progressExpired(entry.updatedAt, now)) {
        scheduleExpiry(store, owner, termKey, PROGRESS_TTL_MS - (now - entry.updatedAt));
        return;
      }
      store.set(terminalProgressAtom, (prev) => withoutEntry(prev, owner, termKey));
    }, delay),
  );
}

export function handleTerminalProgress(
  store: Store,
  payload: TerminalProgressPayload,
  now: number = Date.now(),
): void {
  const owner = payload.session_id ?? FREE_BUCKET;
  const ownerLive = owner === FREE_BUCKET || !isSessionClosed(owner);
  store.set(terminalProgressAtom, (prev) => applyTerminalProgress(prev, payload, now, ownerLive));
  const stored = store.get(terminalProgressAtom)[owner]?.[payload.term_key];
  if (!stored) {
    cancelExpiry(payload.term_key);
    return;
  }
  if (payload.state !== null) scheduleExpiry(store, owner, payload.term_key, PROGRESS_TTL_MS);
}

function sameEntry(a: ProgressEntry | null, b: ProgressEntry | null): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return a.state === b.state && a.value === b.value && a.ptyId === b.ptyId;
}

const rowAtoms = new Map<string, Atom<ProgressEntry | null>>();

export function rowProgressAtomFor(owner: string): Atom<ProgressEntry | null> {
  let rowAtom = rowAtoms.get(owner);
  if (!rowAtom) {
    rowAtom = selectAtom(terminalProgressAtom, (record) => rowProgress(record, owner), sameEntry);
    rowAtoms.set(owner, rowAtom);
  }
  return rowAtom;
}

const termAtoms = new Map<string, Atom<ProgressEntry | null>>();

export function termProgressAtomFor(termKey: string): Atom<ProgressEntry | null> {
  let termAtom = termAtoms.get(termKey);
  if (!termAtom) {
    termAtom = selectAtom(
      terminalProgressAtom,
      (record) => {
        for (const bucket of Object.values(record)) {
          if (termKey in bucket) return bucket[termKey];
        }
        return null;
      },
      sameEntry,
    );
    termAtoms.set(termKey, termAtom);
  }
  return termAtom;
}

function belongsToSession(termKey: string, sessionId: string): boolean {
  return termKey === sessionId || termKey.startsWith(`${sessionId}::`);
}

onSessionPruned((sessionId) => {
  for (const [termKey, owner] of [...timerOwners]) {
    if (owner === sessionId) cancelExpiry(termKey);
  }
  rowAtoms.delete(sessionId);
  for (const termKey of [...termAtoms.keys()]) {
    if (belongsToSession(termKey, sessionId)) termAtoms.delete(termKey);
  }
});
