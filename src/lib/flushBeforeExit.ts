import { flushPendingDeletes } from "@/stores/pendingDeletes";
import { flushLayoutSave } from "@/stores/layoutPersistence";

const FLUSH_CAP_MS = 5_000;

// The cap keeps a stuck backend delete or save from wedging a close or restart.
export async function flushBeforeExit(): Promise<void> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      Promise.all([flushPendingDeletes(), flushLayoutSave()]),
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, FLUSH_CAP_MS);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}
