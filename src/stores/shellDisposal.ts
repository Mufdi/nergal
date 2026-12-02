import { invoke } from "@/lib/tauri";
import { FREE_SHELL_OWNER } from "@/lib/shellPane";

let disposer: ((shellId: string) => void) | null = null;

export function setShellDisposer(fn: ((shellId: string) => void) | null): void {
  disposer = fn;
}

export function disposeShells(shellIds: string[]): void {
  for (const shellId of shellIds) {
    void Promise.resolve(invoke("kill_aux_shell", { sessionId: FREE_SHELL_OWNER, shellId })).catch(() => {});
    disposer?.(shellId);
  }
}
