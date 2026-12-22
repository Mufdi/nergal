import { createStore } from "jotai";
import type { TerminalAlertPayload } from "@/lib/types";
import { isSessionClosed, onSessionPruned, sessionScopedMapAtom } from "./sessionScope";
import { activeSessionIdAtom } from "./workspace";

type Store = ReturnType<typeof createStore>;

export const BELL_GLOW_MS = 10_000;

const glowTimers = new Map<string, ReturnType<typeof setTimeout>>();

function cancelGlowTimer(owner: string): void {
  const timer = glowTimers.get(owner);
  if (timer === undefined) return;
  clearTimeout(timer);
  glowTimers.delete(owner);
}

export const terminalBellAtom = sessionScopedMapAtom<number>({});
onSessionPruned(cancelGlowTimer);

export function applyBell(
  prev: Record<string, number>,
  owner: string | null,
  activeId: string | null,
  now: number,
  ownerLive: boolean,
): Record<string, number> {
  if (owner === null || owner === activeId || !ownerLive) return prev;
  return { ...prev, [owner]: now + BELL_GLOW_MS };
}

export function clearBell(prev: Record<string, number>, owner: string): Record<string, number> {
  if (!(owner in prev)) return prev;
  const { [owner]: _cleared, ...rest } = prev;
  return rest;
}

export function bellGlowActive(map: Record<string, number>, owner: string, now: number): boolean {
  const expiry = map[owner];
  return expiry !== undefined && expiry > now;
}

export function handleBell(store: Store, payload: TerminalAlertPayload, now: number = Date.now()): void {
  const owner = payload.session_id;
  if (owner === null) return;
  const ownerLive = !isSessionClosed(owner);
  const activeId = store.get(activeSessionIdAtom);
  const prev = store.get(terminalBellAtom);
  const next = applyBell(prev, owner, activeId, now, ownerLive);
  if (next === prev) return;
  store.set(terminalBellAtom, next);
  cancelGlowTimer(owner);
  glowTimers.set(
    owner,
    setTimeout(() => {
      glowTimers.delete(owner);
      store.set(terminalBellAtom, (current) => clearBell(current, owner));
    }, BELL_GLOW_MS),
  );
}

export function watchBellActivation(store: Store): () => void {
  return store.sub(activeSessionIdAtom, () => {
    const activeId = store.get(activeSessionIdAtom);
    if (activeId === null) return;
    cancelGlowTimer(activeId);
    store.set(terminalBellAtom, (prev) => clearBell(prev, activeId));
  });
}
