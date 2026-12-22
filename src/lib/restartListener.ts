import { invoke, listen } from "@/lib/tauri";
import { flushBeforeExit } from "@/lib/flushBeforeExit";

export function listenBeforeRestart(): Promise<() => void> {
  return listen<unknown>("app:before-restart", async () => {
    try {
      await flushBeforeExit();
    } finally {
      await invoke("restart_ready").catch(() => {});
    }
  });
}
