import { appStore } from "./jotaiStore";
import { toastsAtom } from "./toast";
import { invoke } from "@/lib/tauri";

export interface RecoveryItem {
  sessionId: string;
  path: string;
  content: string;
}

let recovered: string[] = [];
/// Every text the exit still has to save.
const failed = new Map<string, RecoveryItem>();
/// The ones the error toast lists. Closing it empties this and never `failed`.
const offered = new Set<string>();
let failedToastOpen = false;

function listPaths(paths: string[]): string {
  return paths.length === 1 ? paths[0] : `${paths.length} files: ${paths.join(", ")}`;
}

export function announceRecovered(paths: string[]): void {
  if (paths.length === 0) return;
  recovered = [...recovered, ...paths];
  appStore.set(toastsAtom, {
    id: "recovery-saved",
    message: "Unsaved text recovered",
    description: listPaths(recovered),
    type: "info",
    duration: null,
    onClose: () => {
      recovered = [];
    },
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
  offered.delete(key);
}

export function addFailedCopies(items: [string, RecoveryItem][]): void {
  if (items.length === 0) return;
  for (const [key, item] of items) {
    failed.set(key, item);
    offered.add(key);
  }
  showFailed();
}

function offeredCopies(): [string, RecoveryItem][] {
  return failedCopies().filter(([key]) => offered.has(key));
}

function showFailed(): void {
  const paths = offeredCopies().map(([, item]) => item.path);
  if (paths.length === 0) return;
  failedToastOpen = true;
  appStore.set(toastsAtom, {
    id: "recovery-failed",
    message: "Could not save a recovery copy",
    description: listPaths(paths),
    type: "error",
    duration: null,
    onClose: () => {
      failedToastOpen = false;
      offered.clear();
    },
    action: {
      label: "Copy text",
      onClick: () => {
        failedToastOpen = false;
        void copyFailedText();
      },
    },
  });
}

async function copyFailedText(): Promise<void> {
  const items = offeredCopies();
  if (items.length === 0) return;
  const text =
    items.length === 1
      ? items[0][1].content
      : items.map(([, item]) => `${item.path}\n${item.content}`).join("\n\n");
  try {
    await invoke("terminal_clipboard_write", { text });
    for (const [key, item] of items) {
      if (failed.get(key) === item) dropFailedCopy(key);
    }
    // Open again only if a copy failed during the write: its list still names the copied files.
    if (failedToastOpen) showFailed();
    appStore.set(toastsAtom, { message: "Copied", type: "success", skipHistory: true });
  } catch (err) {
    console.error("[recovery] copy to clipboard failed:", err);
    showFailed();
  }
}
