import { relaunch } from "@tauri-apps/plugin-process";
import { flushBeforeExit } from "@/lib/flushBeforeExit";
import { clearFileExitMarks } from "@/lib/fileWork";

export async function relaunchAfterFlush(): Promise<void> {
  await flushBeforeExit();
  try {
    await relaunch();
  } catch (err) {
    clearFileExitMarks();
    throw err;
  }
}
