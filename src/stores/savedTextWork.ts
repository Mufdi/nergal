import type { SavedText } from "@/lib/savedText";
import { diskContent, isPending } from "@/lib/fileAutosaveRules";
import { appStore } from "./jotaiStore";
import { dismissToast, toastsAtom } from "./toast";
import { writeRecoveryCopy } from "./fileRecovery";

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
): Promise<void> {
  await saveWithinLimit(targets);
  const copies = targets.filter(needsExitCopy).map(async (held) => {
    const record = held.saved.record!;
    await writeRecoveryCopy({ ...place(held), content: diskContent(record) }, false);
    held.exitCopy = record.text;
  });
  for (const result of await Promise.allSettled(copies)) {
    if (result.status === "rejected") console.error(`[${scope}] recovery copy failed at exit:`, result.reason);
  }
}

export function clearUnseenToast(held: HeldText, id: string): void {
  if (held.toast === null) return;
  held.toast = null;
  dismissToast(id);
}

/// A text without a view has no place for its notice.
export function announceUnseen(
  held: HeldText,
  { id, name, duration }: { id: string; name: () => string; duration?: null },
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
    description: record?.conflict ? "Autosave is paused. Open the note to choose a version." : problem,
  });
}
