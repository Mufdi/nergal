import { atom } from "jotai";
import type { Workspace } from "./workspace";

export const layoutRestoredAtom = atom(false);

export function resetLayoutPersistenceForTests() {}

export async function restoreLayoutOnce(
  _workspaces: Workspace[],
  _nextFrame: (cb: () => void) => unknown = requestAnimationFrame,
): Promise<void> {}

export function startLayoutPersistence(): () => void {
  return () => {};
}

export function hasPendingLayoutSave(): boolean {
  return false;
}

export async function flushLayoutSave(): Promise<void> {}
