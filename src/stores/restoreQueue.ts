import { atom } from "jotai";
import { createLaunchQueue } from "@/lib/launchQueue";
import { appStore } from "./jotaiStore";

export const RESTORE_LAUNCH_TIMEOUT_MS = 8000;

export const queuedLaunchIdsAtom = atom<ReadonlySet<string>>(new Set<string>());

export const restoreLaunchQueue = createLaunchQueue({
  timeoutMs: RESTORE_LAUNCH_TIMEOUT_MS,
  setTimer: (fn, ms) => setTimeout(fn, ms),
  clearTimer: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
  onChange: (ids) => appStore.set(queuedLaunchIdsAtom, new Set(ids)),
});

export function resetRestoreQueueForTests() {
  for (const id of restoreLaunchQueue.queued()) restoreLaunchQueue.drop(id);
  appStore.set(queuedLaunchIdsAtom, new Set<string>());
}
