import { relaunch } from "@tauri-apps/plugin-process";
import { flushBeforeExit } from "@/lib/flushBeforeExit";

export async function relaunchAfterFlush(): Promise<void> {
  await flushBeforeExit();
  await relaunch();
}
