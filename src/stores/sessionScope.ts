import { atom, type PrimitiveAtom } from "jotai";

/// Every `Record<sessionId, T>` atom in the stores MUST be created through
/// `sessionScopedMapAtom`, never via a bare `atom<Record<string, T>>({})`.
/// Registering at the definition site is what lets `pruneSessionStateAction`
/// reclaim every session-keyed map without a hand-maintained list — a manual
/// list rots the moment someone adds a new map and forgets to wire it in.
interface RegistryEntry {
  atom: PrimitiveAtom<Record<string, unknown>>;
  onPrune?: (value: unknown) => void;
}

const registry: RegistryEntry[] = [];

/// Late backend events (progress, bells) for a permanently closed session must not
/// recreate its entries; `workspacesAtom` cannot tell, it still lists a session closed by tab.
const closedSessions = new Set<string>();

/// For per-session side state that a map value cannot identify, such as a timer keyed by session.
const pruneHooks: Array<(sessionId: string) => void> = [];

export function onSessionPruned(hook: (sessionId: string) => void): void {
  pruneHooks.push(hook);
}

export function sessionScopedMapAtom<T>(
  initial: Record<string, T> = {},
  onPrune?: (value: T) => void,
): PrimitiveAtom<Record<string, T>> {
  const mapAtom = atom(initial);
  registry.push({
    atom: mapAtom as PrimitiveAtom<Record<string, unknown>>,
    onPrune: onPrune as ((value: unknown) => void) | undefined,
  });
  return mapAtom;
}

/// Reclaims one session's entry from every registered map. Fires only at
/// permanent-close time (finalize / grace-delete) — never at soft-close,
/// which must keep state alive for the undo window (design D2).
export const pruneSessionStateAction = atom(null, (get, set, sessionId: string) => {
  closedSessions.add(sessionId);
  for (const hook of pruneHooks) hook(sessionId);
  for (const { atom: mapAtom, onPrune } of registry) {
    const current = get(mapAtom);
    if (!(sessionId in current)) continue;
    onPrune?.(current[sessionId]);
    const { [sessionId]: _dropped, ...rest } = current;
    set(mapAtom, rest);
  }
});

export function isSessionClosed(sessionId: string): boolean {
  return closedSessions.has(sessionId);
}

export function reopenSessionState(sessionId: string): void {
  closedSessions.delete(sessionId);
}
