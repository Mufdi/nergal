import { appStore } from "./jotaiStore";
import { toastsAtom } from "./toast";
import { invoke } from "@/lib/tauri";

export interface RecoveryItem {
  sessionId: string;
  path: string;
  content: string;
}

let recovered: string[] = [];
const failed = new Map<string, RecoveryItem>();

function fileName(path: string): string {
  return path.split(/[/\\]/).pop() ?? path;
}

function summarize(paths: string[]): string {
  return paths.length === 1 ? fileName(paths[0]) : `${paths.length} files`;
}

export function announceRecovered(paths: string[]): void {
  if (paths.length === 0) return;
  recovered = [...recovered, ...paths];
  appStore.set(toastsAtom, {
    id: "recovery-saved",
    message: `Unsaved text recovered: ${summarize(recovered)}`,
    description: recovered.join(", "),
    type: "info",
    duration: null,
    literalTitle: true,
    action: {
      label: "Show copy",
      onClick: () => {
        recovered = [];
        invoke("open_recovery_folder").catch((err: unknown) => {
          console.error("[recovery] could not open the folder:", err);
        });
      },
    },
  });
}

export async function announceRecoveredFiles(): Promise<void> {
  try {
    const notices = await invoke<{ path: string }[]>("take_recovery_notices");
    announceRecovered((notices ?? []).map((notice) => notice.path));
  } catch (err) {
    console.error("[recovery] could not read the recovery copies:", err);
  }
}

export function writeRecoveryCopy(item: RecoveryItem, announced: boolean): Promise<void> {
  return invoke("write_recovery_copy", { ...item, announced });
}

export function hasFailedCopies(): boolean {
  return failed.size > 0;
}

export function failedCopies(): [string, RecoveryItem][] {
  return [...failed];
}

export function dropFailedCopy(key: string): void {
  failed.delete(key);
}

export function addFailedCopies(items: [string, RecoveryItem][]): void {
  if (items.length === 0) return;
  for (const [key, item] of items) failed.set(key, item);
  showFailed();
}

function showFailed(): void {
  if (failed.size === 0) return;
  const paths = [...failed.values()].map((item) => item.path);
  appStore.set(toastsAtom, {
    id: "recovery-failed",
    message: `Could not save a recovery copy: ${summarize(paths)}`,
    description: paths.join(", "),
    type: "error",
    duration: null,
    literalTitle: true,
    action: { label: "Copy text", onClick: () => void copyFailedText() },
  });
}

async function copyFailedText(): Promise<void> {
  const items = failedCopies();
  if (items.length === 0) return;
  const text =
    items.length === 1
      ? items[0][1].content
      : items.map(([, item]) => `${item.path}\n${item.content}`).join("\n\n");
  try {
    await invoke("terminal_clipboard_write", { text });
    for (const [key, item] of items) {
      if (failed.get(key) === item) failed.delete(key);
    }
    appStore.set(toastsAtom, { message: "Copied", type: "success", skipHistory: true });
  } catch (err) {
    console.error("[recovery] copy to clipboard failed:", err);
    showFailed();
  }
}
