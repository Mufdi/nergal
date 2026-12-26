import { useAtomValue, Provider } from "jotai";
import { EditorView } from "@codemirror/view";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";
import { fake } from "./fakeFileBackend";
import { FileTabEditor } from "@/components/editor/FileTabEditor";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { openFileTab } from "@/lib/openFileTab";
import { noteFileModified } from "@/stores/fileAutosave";
import { appStore } from "@/stores/jotaiStore";
import {
  activeTabAtom,
  activeTabIdAtom,
  closeTabAction,
  openTabAction,
  reopenTabAction,
  tabStateMapAtom,
} from "@/stores/rightPanel";
import { closedTabsStackAtom, focusZoneAtom, type FocusZone } from "@/stores/shortcuts";
import { activeSessionIdAtom, workspacesAtom, type Session } from "@/stores/workspace";

vi.mock("@/lib/tauri", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    invoke: (cmd: string, args?: Record<string, unknown>) => backend.invoke(cmd, args),
    listen: (event: string, handler: (payload: unknown) => void) => backend.listen(event, handler),
    subscribe: () => () => {},
    generateId: (prefix = "id") => `${prefix}-test`,
  };
});
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => false,
  hasFindEntry: () => false,
  destroy: () => {},
  focusActive: () => {},
  fitActive: () => {},
  writeToSession: () => {},
  sendSpecialKeyToActive: () => {},
  openTerminalFind: () => {},
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setFullscreen: async () => {} }) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-shell", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return { open: async (target: unknown) => void backend.opened.push(target) };
});

export const REPO = "/work/proj";
export const FIVE_LINES = "one\ntwo\nthree\nfour\nfive";

export const tabIdOf = (path: string) => `file:${path}`;

let counter = 0;

function Panel() {
  const tab = useAtomValue(activeTabAtom);
  if (tab?.type !== "file") return null;
  return (
    <FileTabEditor
      key={tab.id}
      tabId={tab.id}
      filePath={tab.data?.path as string}
      sessionId={tab.data?.sessionId as string}
      gotoLine={(tab.data?.line as number | undefined) ?? null}
    />
  );
}

function Shell() {
  useKeyboardShortcuts();
  return (
    <>
      <div data-focus-zone="terminal">
        <textarea aria-label="terminal input" />
      </div>
      <div data-focus-zone="panel">
        <Panel />
      </div>
    </>
  );
}

export const tick = async (ms = 0) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

const run = async (effect: () => void) => {
  await act(async () => effect());
  await tick(50);
};

const dispatch = Document.prototype.dispatchEvent;

// happy-dom fires `selectionchange` inside the call that moved the selection, which re-enters
// CodeMirror mid-update. The tests move the cursor through the view, so nothing needs the event.
function muteSelectionChange() {
  document.dispatchEvent = (event: Event) =>
    event.type === "selectionchange" ? true : dispatch.call(document, event);
}

// The autosave store outlives a test, so each one gets sessions of its own.
export function createPreviewWorld() {
  muteSelectionChange();
  counter += 1;
  const sessionId = `preview-s${counter}`;
  const otherSessionId = `preview-other${counter}`;
  const session = (id: string): Session => ({
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: 0,
  });

  appStore.set(tabStateMapAtom, {});
  appStore.set(closedTabsStackAtom, []);
  appStore.set(focusZoneAtom, "panel");
  appStore.set(workspacesAtom, [
    {
      id: "w1",
      name: "proj",
      repo_path: REPO,
      sessions: [session(sessionId), session(otherSessionId)],
      created_at: 0,
      is_git: true,
    },
  ]);
  appStore.set(activeSessionIdAtom, sessionId);

  const { container } = render(
    <Provider store={appStore}>
      <Shell />
    </Provider>,
  );

  const panel = () => container.querySelector<HTMLElement>("[data-focus-zone='panel']")!;
  const maybeView = () => {
    const el = panel().querySelector<HTMLElement>(".cm-editor");
    return el ? EditorView.findFromDOM(el) : null;
  };
  const view = () => {
    const found = maybeView();
    if (!found) throw new Error("editor not on screen");
    return found;
  };

  const tab = (path: string, owner = sessionId) =>
    appStore.get(tabStateMapAtom)[owner]?.tabs.find((t) => t.id === tabIdOf(path));

  async function open(path: string, onDisk: string, owner = sessionId) {
    fake.disk.set(fake.key(owner, path), onDisk);
    await run(() => {
      appStore.set(activeSessionIdAtom, owner);
      appStore.set(openTabAction, {
        tab: { id: tabIdOf(path), type: "file", label: path.split("/").pop()!, data: { path, sessionId: owner } },
      });
    });
  }

  const button = (name: "Source" | "Preview") => screen.getByRole("button", { name });
  const select = (name: "Source" | "Preview") => run(() => button(name).click());

  return {
    container,
    sessionId,
    otherSessionId,
    panel,
    view,
    tab,
    open,
    select,
    run,
    button,
    pressed: (name: "Source" | "Preview") => button(name).getAttribute("aria-pressed"),
    hasToggle: () =>
      (["Source", "Preview"] as const).map((name) => screen.queryByRole("button", { name }) !== null),
    // `visibility` keeps the editor mounted and laid out, so presence in the DOM says nothing.
    editorVisible: () => {
      for (let el: HTMLElement | null = view().dom; el; el = el.parentElement) {
        if (el.hidden || el.style.visibility === "hidden" || el.style.display === "none") return false;
        if (el.classList.contains("invisible") || el.classList.contains("hidden")) return false;
      }
      return true;
    },
    heading: (name: string, level = 1) => screen.queryByRole("heading", { name, level }),
    cursorLine: () => view().state.doc.lineAt(view().state.selection.main.head).number,
    replaceText: (text: string) =>
      run(() =>
        view().dispatch({ changes: { from: 0, to: view().state.doc.length, insert: text }, userEvent: "input.type" }),
      ),
    press: (name: string) => run(() => screen.getByRole("button", { name }).click()),
    activate: (path: string) => run(() => appStore.set(activeTabIdAtom, tabIdOf(path))),
    close: (path: string) => run(() => appStore.set(closeTabAction, tabIdOf(path))),
    reopen: () => run(() => void appStore.set(reopenTabAction)),
    openAtLine: (rel: string, line: number) =>
      run(() => {
        const path = `${REPO}/${rel}`;
        openFileTab({ resolved: { path, rel, alias: path, line }, sessionId, line });
      }),
    fileChanged: (path: string, text: string) => {
      fake.disk.set(fake.key(sessionId, path), text);
      return run(() => noteFileModified(path));
    },
    zone: (zone: FocusZone) => run(() => appStore.set(focusZoneAtom, zone)),
    focusEditor: () => run(() => view().focus()),
    terminalInput: () => screen.getByRole("textbox", { name: "terminal input" }),
    keyDown: (init: KeyboardEventInit) => run(() => void fireEvent.keyDown(document.activeElement ?? document.body, init)),
    async leaderShiftM() {
      await this.keyDown({ key: " ", code: "Space", ctrlKey: true });
      await this.keyDown({ key: "M", code: "KeyM", shiftKey: true });
    },
  };
}

export type PreviewWorld = ReturnType<typeof createPreviewWorld>;
