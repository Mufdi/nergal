import type { SavedText } from "@/lib/savedText";
import { diskContent, isPending } from "@/lib/fileAutosaveRules";
import { appStore } from "./jotaiStore";
import { dismissToast, toastsAtom } from "./toast";
import {
  addFailedCopies,
  announceRecovered,
  dropFailedCopy,
  writeRecoveryCopy,
  type RecoveryItem,
} from "./fileRecovery";

const SAVE_LIMIT_MS = 2_000;

/// A text that a store owns, so that it can outlive every view of it.
export interface HeldText {
  saved: SavedText;
  listeners: { readonly size: number };
  toast: string | null;
  /// Text that the current exit already copied.
  exitCopy: string | null;
}

export const isHeldPending = (held: HeldText) => held.saved.record !== null && isPending(held.saved.record);

export const needsExitCopy = (held: HeldText) => isHeldPending(held) && held.exitCopy !== held.saved.record?.text;

export async function saveWithinLimit(targets: HeldText[]): Promise<void> {
  let limit: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    Promise.all(targets.map((held) => held.saved.save())),
    new Promise<void>((resolve) => {
      limit = setTimeout(resolve, SAVE_LIMIT_MS);
    }),
  ]);
  clearTimeout(limit);
}

/// Saves what it can, and keeps a recovery copy of the rest.
export async function copyForExit<T extends HeldText>(
  targets: T[],
  place: (held: T) => { sessionId: string; path: string },
  scope: string,
  /// `running`: the copies of a removal under way, waited for so that one text gets one copy.
  prune?: { running: Iterable<Promise<void>>; isHeld: (held: T) => boolean },
): Promise<void> {
  await Promise.all([saveWithinLimit(targets), ...(prune?.running ?? [])]);
  const live = prune ? targets.filter(prune.isHeld) : targets;
  const copies = live.filter(needsExitCopy).map(async (held) => {
    const record = held.saved.record!;
    await writeRecoveryCopy({ ...place(held), content: diskContent(record) }, false);
    held.exitCopy = record.text;
  });
  for (const result of await Promise.allSettled(copies)) {
    if (result.status === "rejected") console.error(`[${scope}] recovery copy failed at exit:`, result.reason);
  }
}

/// Before a session goes: saves what it can, and announces a recovery copy of the rest.
export async function copyForPrune<T extends HeldText>(
  targets: T[],
  place: (held: T) => { sessionId: string; path: string },
  failedKey: (held: T) => string,
  exiting: () => boolean,
): Promise<void> {
  await saveWithinLimit(targets);
  const saved: string[] = [];
  const lost: [string, RecoveryItem][] = [];
  await Promise.all(
    targets.filter(needsExitCopy).map(async (held) => {
      const { record } = held.saved;
      const item = { ...place(held), content: diskContent(record!) };
      // A toast would die with the app; an unannounced copy is shown by the next launch.
      const announced = !exiting();
      try {
        await writeRecoveryCopy(item, announced);
        // An exit that waited for this copy may run before the document is dropped.
        held.exitCopy = record!.text;
        dropFailedCopy(failedKey(held));
        if (announced) saved.push(item.path);
      } catch (err) {
        console.error("[recovery] copy failed:", err);
        lost.push([failedKey(held), item]);
      }
    }),
  );
  announceRecovered(saved);
  addFailedCopies(lost);
}

export function clearUnseenToast(held: HeldText, id: string): void {
  if (held.toast === null) return;
  held.toast = null;
  dismissToast(id);
}

/// A text without a view has no place for its notice.
export function announceUnseen(
  held: HeldText,
  { id, name, duration, subject = "note" }: { id: string; name: () => string; duration?: null; subject?: "note" | "file" },
): void {
  const record = held.saved.record;
  const problem = record?.conflict?.kind ?? record?.error ?? null;
  if (problem === null || held.listeners.size > 0) return clearUnseenToast(held, id);
  if (held.toast === problem) return;
  held.toast = problem;
  appStore.set(toastsAtom, {
    id,
    type: "error",
    duration,
    message: record?.conflict
      ? `${name()} ${record.conflict.kind === "changed" ? "changed on disk" : "was deleted"}`
      : `${name()} was not saved`,
    description: record?.conflict ? `Autosave is paused. Open the ${subject} to choose a version.` : problem,
  });
}
