import { invoke } from "@/lib/tauri";
import type { Toast } from "@/stores/toast";

export async function announceCodexUpdate(notify: (toast: Toast) => void): Promise<void> {
  const latest = await invoke<string | null>("check_codex_update").catch(() => null);
  if (!latest) return;
  notify({
    id: "codex-update",
    type: "info",
    message: "Codex update available",
    description: `Codex v${latest} is out. Run "codex update" in a terminal.`,
  });
}
