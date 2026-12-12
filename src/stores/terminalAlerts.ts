import { createStore } from "jotai";
import type { TerminalAlertPayload } from "@/lib/types";
import { sessionScopedMapAtom } from "./sessionScope";

type Store = ReturnType<typeof createStore>;

export const BELL_GLOW_MS = 10_000;

export const terminalBellAtom = sessionScopedMapAtom<number>({});

export function applyBell(
  prev: Record<string, number>,
  _owner: string | null,
  _activeId: string | null,
  _now: number,
  _ownerLive: boolean,
): Record<string, number> {
  return prev;
}

export function clearBell(prev: Record<string, number>, _owner: string): Record<string, number> {
  return prev;
}

export function bellGlowActive(_map: Record<string, number>, _owner: string, _now: number): boolean {
  return false;
}

export function handleBell(_store: Store, _payload: TerminalAlertPayload, _now: number = Date.now()): void {}

export function watchBellActivation(_store: Store): () => void {
  return () => {};
}
