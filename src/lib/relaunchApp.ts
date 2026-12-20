import { relaunch } from "@tauri-apps/plugin-process";

export async function relaunchAfterFlush(): Promise<void> {
  await relaunch();
}
