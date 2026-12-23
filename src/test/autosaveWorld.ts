import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider, useAtomValue } from "jotai";
import { EditorView } from "@codemirror/view";
import { vi } from "vitest";
import { App } from "@/App";
import { FileTabEditor } from "@/components/editor/FileTabEditor";
import { TabBar } from "@/components/ui/TabBar";
import { getActiveConfirm, resolveConfirm } from "@/lib/confirm";
import { runUiAction } from "@/lib/ctl/uiAction";
import { relaunchAfterFlush } from "@/lib/relaunchApp";
import { appStore } from "@/stores/jotaiStore";
import * as autosave from "@/stores/fileAutosave";
import { deleteSessionWithGraceAction, deleteWorkspaceWithGraceAction } from "@/stores/pendingDeletes";
import {
  activeTabAtom,
  activeTabIdAtom,
  closeTabAction,
  discardTabAction,
  openTabAction,
  reopenTabAction,
  setDirtyAction,
  tabStateMapAtom,
} from "@/stores/rightPanel";
import { softCloseSessionAction, undoSessionCloseAction } from "@/stores/sessionTabs";
import { activeSessionIdAtom, sessionTabIdsAtom, workspacesAtom, type Session, type Workspace } from "@/stores/workspace";
import { fake } from "./fakeFileBackend";
import { fakeToast, type RaisedToast } from "./fakeToast";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

export const tabIdOf = (path: string) => `file:${path}`;

function Panel() {
  const tab = useAtomValue(activeTabAtom);
  if (tab?.type !== "file") return null;
  return createElement(FileTabEditor, {
    key: tab.id,
    tabId: tab.id,
    filePath: tab.data?.path as string,
    sessionId: tab.data?.sessionId as string,
    gotoLine: null,
  });
}

function session(id: string): Session {
  return {
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: 0,
  };
}

export function createWorld() {
  const workspace: Workspace = {
    id: "w1",
    name: "proj",
    repo_path: "/work/proj",
    sessions: [session("s1"), session("s2")],
    created_at: 0,
    is_git: true,
  };
  appStore.set(workspacesAtom, [workspace]);
  appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
  appStore.set(activeSessionIdAtom, "s1");

  const roots: { root: Root; host: HTMLElement }[] = [];

  async function mount(node: Parameters<Root["render"]>[0]): Promise<HTMLElement> {
    const host = document.createElement("div");
    document.body.appendChild(host);
    const root = createRoot(host);
    roots.push({ root, host });
    await act(async () => root.render(createElement(Provider, { store: appStore }, node)));
    return host;
  }

  let panel: HTMLElement | null = null;
  let tabBar: HTMLElement | null = null;

  const tick = async (ms = 0) => {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });
  };

  const run = async (effect: () => void) => {
    await act(async () => effect());
    await tick();
  };

  function maybeView(): EditorView | null {
    const el = panel?.querySelector<HTMLElement>(".cm-editor");
    return el ? EditorView.findFromDOM(el) : null;
  }

  function view(): EditorView {
    const found = maybeView();
    if (!found) throw new Error("editor not on screen");
    return found;
  }

  const tabOf = (sessionId: string, path: string) =>
    appStore.get(tabStateMapAtom)[sessionId]?.tabs.find((t) => t.id === tabIdOf(path));

  async function show(sessionId: string, path: string): Promise<void> {
    panel ??= await mount(createElement(Panel));
    await run(() => {
      appStore.set(activeSessionIdAtom, sessionId);
      appStore.set(activeTabIdAtom, tabIdOf(path));
    });
  }

  async function open(sessionId: string, path: string, onDisk?: string): Promise<void> {
    if (onDisk !== undefined) fake.disk.set(fake.key(sessionId, path), onDisk);
    await run(() => {
      appStore.set(activeSessionIdAtom, sessionId);
      appStore.set(openTabAction, {
        tab: { id: tabIdOf(path), type: "file", label: path.split("/").pop() ?? path, data: { path, sessionId } },
      });
    });
    await show(sessionId, path);
  }

  const lineEnd = () => view().state.doc.line(1).to;

  const type = async (insert: string, at?: number) => {
    await run(() => view().dispatch({ changes: { from: at ?? lineEnd(), insert }, userEvent: "input.type" }));
  };

  const replaceText = async (text: string) => {
    await run(() =>
      view().dispatch({ changes: { from: 0, to: view().state.doc.length, insert: text }, userEvent: "input.type" }),
    );
  };

  const disk = (sessionId: string, path: string) => fake.disk.get(fake.key(sessionId, path));
  const writeDisk = (sessionId: string, path: string, text: string) => void fake.disk.set(fake.key(sessionId, path), text);
  const screen = () => panel?.textContent ?? "";

  async function press(label: string): Promise<void> {
    const button = [...(panel?.querySelectorAll("button") ?? [])].find((b) => b.textContent?.trim() === label);
    if (!button) throw new Error(`no button "${label}" on screen`);
    await run(() => button.click());
  }

  async function conflict(sessionId: string, path: string): Promise<void> {
    await open(sessionId, path, "A");
    await type(" EDITX");
    writeDisk(sessionId, path, "B");
    await tick(1000);
  }

  async function mountApp(): Promise<void> {
    await mount(createElement(App));
    // The hook listeners register one await after another.
    for (let i = 0; i < 20 && !fake.listeners.get("files:modified")?.size; i += 1) await tick();
    if (!fake.listeners.get("files:modified")?.size) throw new Error("App registered no file listener");
  }

  // Resolves once the window is destroyed, or at once when the handler lets the close through.
  async function quit(): Promise<{ ms: number; disk: Map<string, string>; copies: typeof fake.copies }> {
    const handler = fake.closeHandler;
    if (!handler) throw new Error("App registered no close handler");
    const snapshot = () => ({ disk: new Map(fake.disk), copies: fake.copies.map((c) => ({ ...c })) });
    let ended: ReturnType<typeof snapshot> | null = null;
    fake.onDestroy = () => {
      ended ??= snapshot();
    };
    let prevented = false;
    await act(async () => {
      void handler({
        preventDefault: () => {
          prevented = true;
        },
      });
    });
    if (!prevented) return { ms: 0, ...snapshot() };
    let ms = 0;
    while (!ended && ms < 10_000) {
      await tick(100);
      ms += 100;
    }
    if (!ended) throw new Error("the window was not destroyed within 10 s");
    return { ms, ...(ended as ReturnType<typeof snapshot>) };
  }

  return {
    store: appStore,
    tick,
    run,
    open,
    show,
    hide: () => run(() => appStore.set(activeTabIdAtom, null)),
    switchSession: (sessionId: string) => run(() => appStore.set(activeSessionIdAtom, sessionId)),
    view,
    hasEditor: () => maybeView() !== null,
    text: () => view().state.doc.toString(),
    type,
    replaceText,
    ctrlS: () => run(() => document.dispatchEvent(new Event("nergal:save-file"))),
    press,
    screen,
    disk,
    writeDisk,
    conflict,
    dirty: (sessionId: string, path: string) => tabOf(sessionId, path)?.dirty,
    isOpen: (sessionId: string, path: string) => tabOf(sessionId, path) !== undefined,
    closeTab: (path: string) => run(() => appStore.set(closeTabAction, tabIdOf(path))),
    agentDiscard: async (path: string) => {
      await run(() => appStore.set(discardTabAction, { tabId: tabIdOf(path), discard: true }));
    },
    reopen: () => run(() => appStore.set(reopenTabAction)),
    agentCloseActiveTab: async () => {
      let result: unknown;
      await run(() => {
        result = runUiAction({ id: "close-tab", zone: "panel" });
      });
      return result;
    },
    dialog: () => getActiveConfirm()?.opts ?? null,
    answer: (confirmed: boolean) => run(() => resolveConfirm(confirmed)),
    note: (path: string) => run(() => autosave.noteFileModified(path)),
    async showTabBar(): Promise<HTMLElement> {
      tabBar ??= await mount(createElement(TabBar));
      return tabBar;
    },
    openPlanTab: (id: string, label: string) =>
      run(() => appStore.set(openTabAction, { tab: { id, type: "plan", label } })),
    setDirty: (tabId: string) => run(() => appStore.set(setDirtyAction, { tabId, dirty: true })),
    softClose: (sessionId: string) => run(() => appStore.set(softCloseSessionAction, sessionId)),
    undoClose: (sessionId: string) => run(() => appStore.set(undoSessionCloseAction, sessionId)),
    deleteSession: (id: string) => run(() => appStore.set(deleteSessionWithGraceAction, session(id))),
    deleteWorkspace: () => run(() => appStore.set(deleteWorkspaceWithGraceAction, workspace)),
    mountApp,
    quit,
    async restartFromSettings(): Promise<void> {
      await act(async () => {
        void relaunchAfterFlush().catch(() => {});
      });
      await tick(6000);
    },
    async restartByAgent(): Promise<void> {
      await act(async () => fake.emit("app:before-restart", null));
      await tick(6000);
    },
    lastToast: (id: string): RaisedToast | undefined => fakeToast.raised.filter((t) => t.id === id).pop(),
    async dispose(): Promise<void> {
      for (const { root, host } of roots.splice(0)) {
        await act(async () => root.unmount());
        host.remove();
      }
      panel = null;
      tabBar = null;
      vi.clearAllTimers();
      document.body.innerHTML = "";
    },
  };
}
