import { atom } from "jotai";
import type { createStore } from "jotai";

export interface AgentState {
  enabled: boolean;
  state: "idle" | "active";
  lastActionAt: number;
  dialog?: { kind: string; message: string };
}

export const browserAgentStateAtom = atom<Record<string, AgentState>>({});

type Store = ReturnType<typeof createStore>;

export function startMirrorPush(_store: Store): () => void {
  return () => {};
}

export async function loadAgentAccess(_store: Store, _sessionId: string): Promise<void> {}

export async function listenAgentState(_store: Store): Promise<() => void> {
  return () => {};
}
