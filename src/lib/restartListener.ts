import { listen } from "@/lib/tauri";

export function listenBeforeRestart(): Promise<() => void> {
  return listen<unknown>("app:before-restart", () => {});
}
