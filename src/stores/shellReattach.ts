import { atom } from "jotai";
import { measurePaneCapacity } from "@/components/terminal/paneRoom";
import { waitUntil, type WaitDeps } from "@/components/terminal/waitUntil";
import { appendShellPanes } from "@/lib/paneLayout";
import { FREE_SHELL_OWNER, parseFreeShellKey } from "@/lib/shellPane";
import { invoke } from "@/lib/tauri";
import { configLoadedAtom } from "./config";
import { appStore } from "./jotaiStore";
import { replaceLayoutAction } from "./panes";
import { isToastOpen, toastsAtom } from "./toast";
import { paneLayoutAtom, workspacesAtom } from "./workspace";

/// Live shells without a pane, oldest first.
export const unplacedShellIdsAtom = atom<string[]>([]);

const NOTICE_ID = "ui-reloaded";
const RELOAD_PARAM = "nergal-reload";
const READY_WAIT_MS = 5000;

const frameClock: WaitDeps = {
  now: () => performance.now(),
  nextFrame: () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
};

let started = false;
let stopNoticeUpdates: (() => void) | null = null;

export function resetShellReattachForTests(): void {
  started = false;
  stopNoticeUpdates?.();
  stopNoticeUpdates = null;
}

/// Cleared from the address so a manual reload does not announce the failure again.
function takeCrashMarker(): boolean {
  const address = new URL(window.location.href);
  if (address.searchParams.get(RELOAD_PARAM) !== "crash") return false;
  address.searchParams.delete(RELOAD_PARAM);
  window.history.replaceState(window.history.state, "", address.toString());
  return true;
}

/// Listing also retires the ended shells of the owner.
async function listShells(sessionId: string): Promise<string[]> {
  try {
    const ids = await invoke<string[]>("list_aux_shells", { sessionId });
    return Array.isArray(ids) ? ids : [];
  } catch {
    return [];
  }
}

function waitingDescription(count: number): string | undefined {
  if (count === 0) return undefined;
  const shells = count === 1 ? "1 shell is" : `${count} shells are`;
  return `${shells} still running without a pane. Close a pane or widen the window, then use Open Shell Pane.`;
}

function raiseReloadNotice(update = false): void {
  appStore.set(toastsAtom, {
    id: NOTICE_ID,
    type: "info",
    message: "The interface reloaded after a failure",
    description: waitingDescription(appStore.get(unplacedShellIdsAtom).length),
    duration: null,
    skipHistory: update,
  });
}

export async function reattachFreeShells(clock: WaitDeps = frameClock): Promise<void> {
  if (started) return;
  started = true;
  const crashed = takeCrashMarker();

  const sessionIds = appStore.get(workspacesAtom).flatMap((ws) => ws.sessions.map((s) => s.id));
  await Promise.all(sessionIds.map(listShells));

  // The pane capacity depends on the configured font size and on the pane row.
  await waitUntil(
    () => appStore.get(configLoadedAtom) && document.querySelector("[data-pane-row]") !== null,
    READY_WAIT_MS,
    clock,
  );

  const shellIds = (await listShells(FREE_SHELL_OWNER)).flatMap((key) => parseFreeShellKey(key) ?? []);
  // No await from here: the layout that was measured is the one that gets the panes.
  const { layout, rest } = appendShellPanes(appStore.get(paneLayoutAtom), shellIds, measurePaneCapacity());
  appStore.set(replaceLayoutAction, layout);
  appStore.set(unplacedShellIdsAtom, rest);

  if (!crashed) return;
  raiseReloadNotice();
  stopNoticeUpdates = appStore.sub(unplacedShellIdsAtom, () => {
    if (isToastOpen(NOTICE_ID)) raiseReloadNotice(true);
  });
}
