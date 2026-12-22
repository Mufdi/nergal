import { flushPendingDeletes } from "@/stores/pendingDeletes";
import { flushLayoutSave } from "@/stores/layoutPersistence";
import { flushFilesForExit } from "@/lib/fileWork";

const FLUSH_CAP_MS = 5_000;

const flushRest = () => Promise.all([flushPendingDeletes(), flushLayoutSave()]);

// The cap keeps a stuck backend delete or save from wedging a close or restart.
export async function flushBeforeExit(): Promise<void> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    // The deletes prune tab state, so unsaved file text is saved or copied first.
    const files = flushFilesForExit();
    await Promise.race([
      files ? files.then(flushRest) : flushRest(),
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, FLUSH_CAP_MS);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}
