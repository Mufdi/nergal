import type { ReactNode } from "react";
import { act, render } from "@testing-library/react";
import { Provider } from "jotai";
import { vi } from "vitest";

import { Sidebar } from "@/components/layout/Sidebar";
import { ConfirmHost } from "@/components/ui/ConfirmHost";
import { getActiveConfirm, resolveConfirm, subscribeConfirm } from "@/lib/confirm";
import { appStore } from "@/stores/jotaiStore";
import { expandedWorkspaceIdsAtom, workspacesAtom, type Session, type Workspace } from "@/stores/workspace";
import { fakeToast } from "@/test/fakeToast";

/// Every test file that uses this mocks `@/lib/tauri`, the toast store, the terminal service and the
/// dialog plugin itself: `vi.mock` is per file.

Object.assign(globalThis, { BASE_UI_ANIMATIONS_DISABLED: true });

export interface Preview {
  at_risk: { session_id: string; session_name: string; folder: string; reason: string }[];
  branches: string[];
}

export const nothingAtRisk = (branches: string[] = []): Preview => ({ at_risk: [], branches });

export const atRisk = (sessionId: string, name: string, folder: string, reason = "uncommitted") => ({
  session_id: sessionId,
  session_name: name,
  folder,
  reason,
});

export function session(id: string, workspaceId: string, name: string, worktree = true): Session {
  return {
    id,
    name,
    workspace_id: workspaceId,
    worktree_path: worktree ? `/repo/.worktrees/nergal/${id}` : null,
    worktree_branch: worktree ? `nergal/${id}` : null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  };
}

let seq = 0;

/// Ids are unique per call: a check or a grace window left behind by one test must not reach the next.
export function workspace(name?: string): Workspace {
  seq += 1;
  const id = `wsd-${seq}`;
  return {
    id,
    name: name ?? `ws-${seq}`,
    repo_path: "/repo",
    sessions: [session(`${id}-root`, id, "root", false), session(`${id}-a`, id, "docs")],
    created_at: 1,
    is_git: true,
  };
}

export type Handler = (args: Record<string, unknown>) => unknown;

export interface Backend {
  calls: [string, Record<string, unknown> | undefined][];
  count: (command: string) => number;
  argsOf: (command: string) => (Record<string, unknown> | undefined)[];
  invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
}

export function backend(workspaces: Workspace[], handlers: Record<string, Handler> = {}): Backend {
  const calls: Backend["calls"] = [];
  return {
    calls,
    count: (command) => calls.filter(([name]) => name === command).length,
    argsOf: (command) => calls.filter(([name]) => name === command).map(([, args]) => args),
    invoke: async (command, args) => {
      calls.push([command, args]);
      const handler = handlers[command];
      if (handler) return handler(args ?? {});
      if (command === "get_workspaces") return workspaces;
      return [];
    },
  };
}

let dialogs = new Set<unknown>();
let unsubscribe: (() => void) | null = null;

export const dialogsShown = () => dialogs.size;

export async function flush(ms = 0): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

export async function mount(workspaces: Workspace[], extra: ReactNode = null, shell?: (children: ReactNode) => ReactNode) {
  dialogs = new Set();
  unsubscribe = subscribeConfirm(() => {
    const active = getActiveConfirm();
    if (active) dialogs.add(active);
  });
  appStore.set(workspacesAtom, workspaces);
  appStore.set(expandedWorkspaceIdsAtom, new Set(workspaces.map((w) => w.id)));
  const tree = (collapsed: boolean) => {
    const children = (
      <>
        <Sidebar collapsed={collapsed} />
        {extra}
        <ConfirmHost />
      </>
    );
    return <Provider store={appStore}>{shell ? shell(children) : children}</Provider>;
  };
  const view = render(tree(false));
  await flush();
  return {
    collapse: async () => {
      view.rerender(tree(true));
      await flush();
    },
  };
}

export async function closeDialogs(): Promise<void> {
  await act(async () => {
    while (getActiveConfirm()) resolveConfirm(false);
  });
}

export async function teardown(): Promise<void> {
  await closeDialogs();
  unsubscribe?.();
  unsubscribe = null;
}

export const dialog = () => document.querySelector<HTMLElement>('[data-slot="dialog-content"]');

export const dialogText = () => dialog()?.textContent ?? "";

/// The dialog takes the focus one frame after it shows; a key sent before that misses it.
export const FOCUS_MS = 50;

export async function focusDialog(): Promise<void> {
  await flush(FOCUS_MS);
  if (!dialog()?.contains(document.activeElement)) throw new Error("the dialog does not hold the focus");
}

export const workspaceRow = (id: string) => document.querySelector<HTMLElement>(`div[data-workspace-id="${id}"]`);

export const undoToasts = () => fakeToast.raised.filter((toast) => toast.message === "Workspace removed");

export async function click(element: HTMLElement | null | undefined): Promise<void> {
  await act(async () => element?.click());
  await flush();
}

export async function askToRemove(id: string): Promise<void> {
  await click(workspaceRow(id)?.querySelector<HTMLElement>('[aria-label="Remove workspace"]'));
}

export async function key(
  name: string,
  code: string,
  init: KeyboardEventInit = {},
  target: EventTarget = document.activeElement ?? document.body,
): Promise<KeyboardEvent> {
  const event = new KeyboardEvent("keydown", { key: name, code, bubbles: true, cancelable: true, ...init });
  await act(async () => {
    target.dispatchEvent(event);
  });
  await flush();
  return event;
}

export const enter = (init: KeyboardEventInit = {}) => key("Enter", "Enter", init);

export const pressD = (init: KeyboardEventInit = {}) => key("d", "KeyD", init);

/// happy-dom never matches `:hover`, so the query of the hovered row is answered here.
export function stubHover(): (selector: string | null) => void {
  let hovered: string | null = null;
  const all = document.querySelectorAll.bind(document);
  const one = document.querySelector.bind(document);
  const answer = () => (hovered ? Array.from(all(hovered)) : []);
  vi.spyOn(document, "querySelectorAll").mockImplementation(((selector: string) =>
    selector.includes(":hover") ? answer() : all(selector)) as typeof document.querySelectorAll);
  vi.spyOn(document, "querySelector").mockImplementation(((selector: string) =>
    selector.includes(":hover") ? (answer().slice(-1)[0] ?? null) : one(selector)) as typeof document.querySelector);
  return (selector) => {
    hovered = selector;
  };
}

export function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
