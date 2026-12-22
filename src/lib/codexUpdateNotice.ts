import { invoke } from "@/lib/tauri";
import type { Toast } from "@/stores/toast";

export async function announceCodexUpdate(notify: (toast: Toast) => void): Promise<void> {
  const latest = await invoke<string | null>("check_codex_update").catch(() => null);
  if (!latest) return;
  notify({
    // Its own id, so it never shares the slot of Nergal's own update toast.
    id: "codex-update",
    type: "info",
    message: "Codex update available",
    description: `Codex v${latest} is out. Run "codex update" in a terminal.`,
    literalTitle: true,
  });
}
