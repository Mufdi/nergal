import { createElement } from "react";
import { act, fireEvent, render } from "@testing-library/react";
import { vi } from "vitest";
import { fake } from "./fakeFileBackend";
import { fakeToast, resetFakeToast } from "./fakeToast";

vi.mock("@/lib/tauri", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    invoke: (cmd: string, args?: Record<string, unknown>) => backend.invoke(cmd, args),
    listen: (event: string, handler: (payload: unknown) => void) => backend.listen(event, handler),
    subscribe: (event: string, handler: (payload: unknown) => void) => {
      const registration = backend.listen(event, handler);
      return () => void registration.then((off) => off());
    },
    generateId: (prefix = "id") => `${prefix}-test`,
  };
});
vi.mock("@tauri-apps/api/event", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    listen: (event: string, handler: (event: { payload: unknown }) => void) =>
      backend.listen(event, (payload) => handler({ payload })),
    emit: async () => {},
  };
});
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@tauri-apps/api/window", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  const end = async () => backend.onDestroy?.();
  return {
    getCurrentWindow: () => ({
      show: async () => {},
      setFullscreen: async () => {},
      onCloseRequested: async (handler: NonNullable<typeof backend.closeHandler>) => {
        backend.closeHandler = handler;
        return () => {};
      },
      destroy: end,
      close: end,
    }),
  };
});
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: async () => {} }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText: async () => {}, readText: async () => "" }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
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
vi.mock("@/components/layout/Workspace", () => ({ Workspace: () => createElement("div") }));
vi.mock("@/components/notices/NoticeStack", () => ({ NoticeStack: () => null }));
vi.mock("@/components/setup/HooksSetupDialog", () => ({ HooksSetupDialog: () => null }));

/// The debounce of the watcher.
const REPORT_MS = 200;

const dispatch = Document.prototype.dispatchEvent;

// happy-dom fires `selectionchange` inside the call that moved the selection, which re-enters
// CodeMirror mid-update.
function muteSelectionChange() {
  document.dispatchEvent = (event: Event) =>
    event.type === "selectionchange" ? true : dispatch.call(document, event);
}

export interface NoteWrite {
  tabId: string;
  before: string | null;
  content: string;
}

export interface Release {
  release: () => void;
}

function createDisk(notes: Record<string, string>) {
  const disk = new Map(Object.entries(notes));
  const order = Object.keys(notes);
  const trash = new Map<string, string>();
  const writes: NoteWrite[] = [];
  const folderChanges: { path: string; notes: Record<string, string> }[] = [];
  const held: { cmd: string; wait: Promise<void> }[] = [];
  const state = {
    disk,
    trash,
    writes,
    folderChanges,
    failWrites: null as string | null,
    reportWrites: true,
    onText: (_tabId: string, _text: string) => {},
  };
  let created = 0;

  const report = (event: "scratchpad:tab-changed" | "scratchpad:tab-deleted", tabId: string) =>
    fake.emit(event, { tab_id: tabId, hash_hex: "" });

  async function answer<T>(cmd: string, result: T): Promise<T> {
    const at = held.findIndex((h) => h.cmd === cmd);
    if (at >= 0) await held.splice(at, 1)[0].wait;
    return result;
  }

  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    scratchpad_get_path: () => "/scratch/A",
    scratchpad_default_path: () => "/scratch/default",
    scratchpad_get_geometry: () => null,
    scratchpad_list_tabs: () =>
      order.filter((id) => disk.has(id)).map((tab_id, position) => ({ tab_id, position, last_modified_ms: position })),
    scratchpad_read_tab: ({ tabId }) => {
      const id = tabId as string;
      const text = disk.get(id) ?? null;
      if (text !== null) state.onText(id, text);
      return answer("scratchpad_read_tab", text);
    },
    scratchpad_write_tab: ({ tabId, content, expected }) => {
      const id = tabId as string;
      if (state.failWrites) throw state.failWrites;
      const current = disk.get(id) ?? null;
      const wanted = (expected ?? null) as string | null;
      if (wanted !== null && current === null) return answer("scratchpad_write_tab", { status: "missing" });
      // An omitted `expected` means "only where no file is".
      if (current !== null && current !== wanted) {
        state.onText(id, current);
        return answer("scratchpad_write_tab", { status: "changed", disk: current });
      }
      writes.push({ tabId: id, before: current, content: content as string });
      disk.set(id, content as string);
      if (state.reportWrites) setTimeout(() => report("scratchpad:tab-changed", id), REPORT_MS);
      return answer("scratchpad_write_tab", { status: "written" });
    },
    scratchpad_create_tab: () => {
      const id = `new-${(created += 1)}`;
      order.push(id);
      disk.set(id, "");
      return id;
    },
    scratchpad_close_tab: ({ tabId }) => {
      const id = tabId as string;
      const text = disk.get(id);
      if (text !== undefined) trash.set(id, text);
      disk.delete(id);
    },
    scratchpad_restore_tab: ({ tabId }) => {
      const id = tabId as string;
      const text = trash.get(id);
      if (text === undefined || disk.has(id)) return false;
      disk.set(id, text);
      trash.delete(id);
      return true;
    },
    scratchpad_set_path: ({ newPath }) => {
      folderChanges.push({ path: newPath as string, notes: Object.fromEntries(disk) });
      disk.clear();
      return newPath;
    },
    scratchpad_cleanup_tmps: () => 0,
    detect_editors: () => [],
    list_available_agents: () => [],
  };

  return Object.assign(state, {
    handlers,
    report,
    /// The command runs at once and its answer stays back until the release.
    holdAnswer(cmd: string): Release {
      let release = () => {};
      held.push({ cmd, wait: new Promise<void>((resolve) => (release = resolve)) });
      return { release: () => release() };
    },
  });
}

export async function launch(notes: Record<string, string> = { t1: "one" }) {
  vi.useRealTimers();
  vi.resetModules();
  muteSelectionChange();
  fake.reset();
  resetFakeToast();
  document.documentElement.dataset.theme = "v1-dark";
  const backend = createDisk(notes);
  for (const [cmd, handler] of Object.entries(backend.handlers)) fake.handlers.set(cmd, handler);

  const [{ EditorView }, { undo }, { Provider }, { appStore }, store, { ScratchpadPanel }] = await Promise.all([
    import("@codemirror/view"),
    import("@codemirror/commands"),
    import("jotai"),
    import("@/stores/jotaiStore"),
    import("@/stores/scratchpad"),
    import("@/components/scratchpad/ScratchpadPanel"),
  ]);
  vi.useFakeTimers({ now: new Date("2026-03-01T12:00:00Z") });

  const tick = async (ms = 0) => {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });
  };
  const run = async (effect: () => void) => {
    await act(async () => effect());
    await tick();
  };
  const mount = (node: React.ReactNode) => render(createElement(Provider, { store: appStore }, node));

  mount(createElement(ScratchpadPanel));
  await tick(50);

  const panel = () => document.querySelector<HTMLElement>("[data-floating-panel-id='scratchpad']");
  const maybeView = () => {
    const el = panel()?.querySelector<HTMLElement>(".cm-editor");
    return el ? EditorView.findFromDOM(el) : null;
  };
  const view = () => {
    const found = maybeView();
    if (!found) throw new Error("editor not on screen");
    return found;
  };
  const button = (label: string, root: ParentNode | null = panel()) =>
    [...(root?.querySelectorAll("button") ?? [])].find((b) => b.textContent?.trim() === label);
  /// The tab `Scratch n` of the bar, `n` counted over the notes now listed.
  const tab = (n: number) =>
    [...(panel()?.querySelectorAll("span") ?? [])].find((s) => s.textContent === `Scratch ${n}`)?.parentElement ??
    null;

  const openPanel = async () => {
    await run(() => appStore.set(store.scratchpadOpenAtom, true));
    await tick(50);
  };

  const type = async (insert: string, at?: number) => {
    await run(() => {
      const from = at ?? view().state.doc.length;
      view().dispatch({ changes: { from, insert }, selection: { anchor: from + insert.length }, userEvent: "input.type" });
    });
  };

  // The disk reads its settings from this same object, so the tests must write to it, not to a copy.
  return Object.assign(backend, {
    store,
    appStore,
    tick,
    run,
    openPanel,
    view,
    hasEditor: () => maybeView() !== null,
    text: () => view().state.doc.toString(),
    cursor: () => view().state.selection.main.head,
    select: (anchor: number) => run(() => view().dispatch({ selection: { anchor } })),
    type,
    undo: () => run(() => void undo(view())),
    screen: () => panel()?.textContent ?? "",
    hasButton: (label: string) => button(label) !== undefined,
    async press(label: string) {
      const found = button(label);
      if (!found) throw new Error(`no button "${label}" on screen`);
      await run(() => found.click());
    },
    editorFocused: () => view().dom.contains(document.activeElement),
    blur: () => run(() => (document.activeElement as HTMLElement | null)?.blur()),
    tab,
    activeTab: () => appStore.get(store.scratchpadActiveTabIdAtom),
    tabIds: () => appStore.get(store.scratchpadTabsAtom).map((t) => t.tab_id),
    tabMark: (n: number, label: string) => tab(n)?.querySelector(`[aria-label="${label}"]`) ?? null,
    async switchTab(n: number) {
      const found = tab(n);
      if (!found) throw new Error(`no tab Scratch ${n}`);
      await run(() => found.click());
    },
    async closeTab(n: number) {
      const found = panel()?.querySelector<HTMLElement>(`button[aria-label="Close Scratch ${n}"]`);
      if (!found) throw new Error(`no close button for Scratch ${n}`);
      await run(() => found.click());
    },
    restoreTab: () => run(() => void store.restoreLastClosedScratchTab()),
    pressEscape: () => run(() => void fireEvent.keyDown(view().contentDOM, { key: "Escape", code: "Escape" })),
    closePanel: () => run(() => appStore.set(store.scratchpadOpenAtom, false)),
    theme: async (name: "v1-dark" | "v1-light") => {
      await run(() => {
        document.documentElement.dataset.theme = name;
      });
      await tick(20);
    },
    async outside(tabId: string, text: string, { report = true } = {}) {
      backend.disk.set(tabId, text);
      if (report) await run(() => backend.report("scratchpad:tab-changed", tabId));
    },
    async outsideDelete(tabId: string, { report = true } = {}) {
      backend.disk.delete(tabId);
      if (report) await run(() => backend.report("scratchpad:tab-deleted", tabId));
    },
    hold: (cmd: string) => fake.hold(cmd),
    called: (cmd: string) => fake.called(cmd).length,
    copies: fake.copies,
    toasts: () => fakeToast.raised.map((t) => `${t.message} ${typeof t.description === "string" ? t.description : ""}`),

    async openVaultSearch(noteName: string) {
      const [{ VaultSearchModal }, search] = await Promise.all([
        import("@/components/search/VaultSearchModal"),
        import("@/stores/search"),
      ]);
      const path = `/vault/${noteName}.md`;
      fake.handlers.set("search", () => [
        { path, lineNumber: null, lineText: noteName, scope: "vault", score: 1, title: null },
      ]);
      mount(createElement(VaultSearchModal));
      await run(() => {
        appStore.set(search.searchQueryAtom, noteName);
        appStore.set(search.searchModalOpenAtom, true);
      });
      await tick(300);
    },
    async cite() {
      const found = document.querySelector<HTMLElement>('button[aria-label="Cite in scratchpad (Alt+Enter)"]');
      if (!found) throw new Error("no cite button on screen");
      await run(() => found.click());
    },

    /// Opens Settings on the scratchpad section with `path` typed in the folder field.
    async openFolderSettings(path: string) {
      const { SettingsPanel } = await import("@/components/settings/SettingsPanel");
      mount(createElement(SettingsPanel, { open: true, onOpenChange: () => {} }));
      await tick(50);
      const section = document.querySelector<HTMLElement>('[data-section-id="scratchpad"]');
      if (!section) throw new Error("no scratchpad section in Settings");
      await run(() => section.click());
      const input = document.querySelector<HTMLInputElement>("#setting-scratchpad-path")!;
      await run(() => void fireEvent.change(input, { target: { value: path } }));
    },
    async applyFolder() {
      const found = button("Apply", document);
      if (!found) throw new Error("no Apply button");
      await run(() => found.click());
    },

    async mountApp() {
      const { App } = await import("@/App");
      mount(createElement(App));
      for (let i = 0; i < 50 && !fake.closeHandler; i += 1) await tick();
      if (!fake.closeHandler) throw new Error("App registered no close handler");
    },
    /// Resolves once the window is destroyed, or at once when the handler lets the close through.
    async quit() {
      const handler = fake.closeHandler!;
      const snapshot = () => ({ disk: new Map(backend.disk), copies: fake.copies.map((c) => ({ ...c })) });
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
      if (!prevented) return snapshot();
      for (let ms = 0; !ended && ms < 10_000; ms += 100) await tick(100);
      if (!ended) throw new Error("the window was not destroyed within 10 s");
      return ended as ReturnType<typeof snapshot>;
    },
  });
}

export type ScratchpadWorld = Awaited<ReturnType<typeof launch>>;

/// An open panel on `t1`, which holds `one`.
export async function openNotes(notes?: Record<string, string>): Promise<ScratchpadWorld> {
  const world = await launch(notes);
  await world.openPanel();
  return world;
}

/// `t1` with the unsaved text `one mine` against `one theirs` on disk.
export async function inConflict(notes?: Record<string, string>): Promise<ScratchpadWorld> {
  const world = await openNotes(notes);
  await world.type(" mine");
  await world.outside("t1", "one theirs");
  await world.tick(1000);
  return world;
}
