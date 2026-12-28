import { createElement, Fragment, type ReactNode } from "react";
import { act, fireEvent, render, within } from "@testing-library/react";
import { vi } from "vitest";
import { fake } from "./fakeFileBackend";
import { fakeToast, resetFakeToast } from "./fakeToast";
import { createVaultDisk, VAULT } from "./vaultNoteDisk";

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
vi.mock("@tauri-apps/plugin-shell", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return { open: async (target: unknown) => void backend.opened.push(target) };
});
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

const dispatch = Document.prototype.dispatchEvent;

// happy-dom fires `selectionchange` inside the call that moved the selection, which re-enters
// CodeMirror mid-update.
function muteSelectionChange() {
  document.dispatchEvent = (event: Event) =>
    event.type === "selectionchange" ? true : dispatch.call(document, event);
}

/// The debounce of the pinned note watcher.
const WATCHER_MS = 200;

const noteName = (path: string) => (path.split("/").pop() ?? path).replace(/\.md$/i, "");
export const tabIdOf = (absPath: string) => `obsidiannote:${absPath}`;

/// Presence in the DOM says nothing: a hidden editor stays mounted.
function visible(element: Element): boolean {
  for (let el: Element | null = element; el; el = el.parentElement) {
    const html = el as HTMLElement;
    if (html.hidden || html.style.visibility === "hidden" || html.style.display === "none") return false;
    if (el.classList.contains("invisible") || el.classList.contains("hidden")) return false;
  }
  return true;
}

export interface LaunchOptions {
  searchSubdir?: string | null;
  vaultRoot?: string | null;
}

export async function launch(notes: Record<string, string> = { "Plan.md": "# Plan" }, options: LaunchOptions = {}) {
  vi.useRealTimers();
  vi.resetModules();
  muteSelectionChange();
  localStorage.clear();
  fake.reset();
  resetFakeToast();
  document.documentElement.dataset.theme = "v1-light";
  const disk = createVaultDisk(notes);
  const vaultRoot = options.vaultRoot === undefined ? VAULT : options.vaultRoot;
  const config = {
    vault_root: vaultRoot,
    vault_name: "V",
    quick_capture_path: null,
    templates_path: null,
    render_wikilinks: true,
    search_subdir: options.searchSubdir ?? null,
    default_pinned_note_paths: [],
  };
  const pins = new Map<string, string[]>();
  const reinjected: { sessionId: unknown; path: unknown }[] = [];
  const obsidianUris: string[] = [];

  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    ...disk.handlers,
    get_obsidian_config: () => config,
    obsidian_watch_templates: () => [],
    get_annotations: () => [],
    list_available_agents: () => [],
    resolve_vault_note: ({ name }) =>
      [...disk.files.keys()].find((path) => noteName(path) === name) ?? null,
    obsidian_build_uri: ({ path }) => `obsidian://open?vault=V&file=${noteName(path as string)}`,
    obsidian_open_uri: ({ uri }) => void obsidianUris.push(uri as string),
    list_pinned_notes: ({ sessionId }) => pins.get(sessionId as string) ?? [],
    get_context_injection_tier: () => "append_system_prompt_file",
    pin_vault_note: ({ sessionId, path }) => {
      const id = sessionId as string;
      pins.set(id, [...(pins.get(id) ?? []), path as string]);
      return pins.get(id);
    },
    unpin_vault_note: ({ sessionId, path }) => {
      const id = sessionId as string;
      pins.set(id, (pins.get(id) ?? []).filter((p) => p !== path));
      return pins.get(id);
    },
    reinject_pinned_note: ({ sessionId, path }) => void reinjected.push({ sessionId, path }),
    search: () => [],
  };
  for (const [cmd, handler] of Object.entries(handlers)) fake.handlers.set(cmd, handler);

  const [
    { EditorView },
    { Provider },
    { appStore },
    rightPanel,
    workspace,
    shortcuts,
    obsidian,
    sessionColors,
    pinnedNotes,
    leader,
    { RightPanel },
    { useKeyboardShortcuts },
    { TooltipProvider },
  ] = await Promise.all([
    import("@codemirror/view"),
    import("jotai"),
    import("@/stores/jotaiStore"),
    import("@/stores/rightPanel"),
    import("@/stores/workspace"),
    import("@/stores/shortcuts"),
    import("@/stores/obsidian"),
    import("@/stores/sessionColors"),
    import("@/stores/pinnedNotes"),
    import("@/stores/leader"),
    import("@/components/layout/RightPanel"),
    import("@/hooks/useKeyboardShortcuts"),
    import("@/components/ui/tooltip"),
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
  const mount = (node: ReactNode) => render(createElement(Provider, { store: appStore }, node));

  const session = (id: string) => ({
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle" as const,
    created_at: 0,
    updated_at: 0,
  });

  function Shell() {
    useKeyboardShortcuts();
    return createElement(
      TooltipProvider,
      { delay: 0 },
      createElement(Fragment, null, createElement(RightPanel, { collapsed: false })),
    );
  }

  async function enter() {
    await run(() => {
      appStore.set(workspace.workspacesAtom, [
        {
          id: "w1",
          name: "proj",
          repo_path: "/work/proj",
          sessions: [session("s1"), session("s2")],
          created_at: 0,
          is_git: true,
        },
      ]);
      appStore.set(workspace.activeSessionIdAtom, "s1");
      appStore.set(shortcuts.focusZoneAtom, "panel");
      appStore.set(obsidian.obsidianConfigAtom, config);
      appStore.set(sessionColors.liveSessionIdsAtom, new Set(["s1", "s2"]));
    });
  }

  const panel = () => {
    const found = document.querySelector<HTMLElement>("[data-focus-zone='panel']");
    if (!found) throw new Error("no panel on screen");
    return found;
  };
  const inPanel = <T extends Element>(selector: string) => {
    const zone = document.querySelector("[data-focus-zone='panel']");
    return [...(zone?.querySelectorAll<T>(selector) ?? [])].find(visible) ?? null;
  };
  const reading = () => inPanel<HTMLElement>("[data-markdown-view]");
  const maybeView = () => {
    const el = inPanel<HTMLElement>(".cm-editor");
    return el ? EditorView.findFromDOM(el) : null;
  };
  const view = () => {
    const found = maybeView();
    if (!found) throw new Error("the note editor is not on screen");
    return found;
  };
  const maybeButton = (name: string) => within(panel()).queryByRole("button", { name });
  const button = (name: string) => {
    const found = maybeButton(name);
    if (!found) throw new Error(`no button "${name}" in the note view`);
    return found;
  };
  const press = async (name: string) => {
    const found = button(name);
    await run(() => {
      // happy-dom never moves the focus on a press; a browser does unless the press is cancelled.
      if (fireEvent.mouseDown(found)) found.focus();
      fireEvent.mouseUp(found);
      fireEvent.click(found);
    });
  };

  const active = () => document.activeElement as HTMLElement;
  const keyDown = (init: KeyboardEventInit) => run(() => void fireEvent.keyDown(active() ?? document.body, init));

  mount(createElement(Shell));
  await enter();
  await run(() => void obsidian.setupObsidianListeners(appStore));

  const openNote = async (rel: string) => {
    const path = disk.abs(rel);
    await run(() =>
      appStore.set(rightPanel.openTabAction, {
        tab: { id: tabIdOf(path), type: "obsidiannote", label: noteName(path), data: { path } },
      }),
    );
    await tick(50);
  };

  return Object.assign(disk, {
    appStore,
    rightPanel,
    workspace,
    shortcuts,
    obsidian,
    sessionColors,
    pinnedNotes,
    pins,
    reinjected,
    obsidianUris,
    tick,
    run,
    mount,
    panel,
    reading,
    openNote,
    keyDown,
    press,
    button,
    hasButton: (name: string) => maybeButton(name) !== null,
    screen: () => panel().textContent ?? "",
    shown: () => reading()?.textContent ?? "",
    heading: () => reading()?.querySelector("h1")?.textContent ?? null,
    view,
    hasEditor: () => maybeView() !== null,
    text: () => view().state.doc.toString(),
    cursor: () => view().state.selection.main.head,
    line: (n: number) => view().contentDOM.querySelectorAll<HTMLElement>(".cm-line")[n - 1],
    edit: () => press("Edit"),
    editPressed: () => button("Edit").getAttribute("aria-pressed"),
    editDisabled: () => {
      const found = button("Edit") as HTMLButtonElement;
      return found.disabled || found.getAttribute("aria-disabled") === "true";
    },
    /// Every text that can carry the reason of a disabled button, the hover tooltip included.
    async editReason() {
      const found = button("Edit");
      const holders = [found, found.parentElement!];
      for (const holder of holders) {
        await run(() => {
          fireEvent.pointerEnter(holder, { pointerType: "mouse" });
          fireEvent.mouseEnter(holder);
          fireEvent.mouseMove(holder);
        });
      }
      await tick(700);
      const described = holders.flatMap((el) =>
        (el.getAttribute("aria-describedby") ?? "").split(" ").map((id) => document.getElementById(id)?.textContent),
      );
      const own = holders.flatMap((el) => ["title", "aria-description"].map((a) => el.getAttribute(a)));
      const tooltips = [...document.querySelectorAll('[data-slot="tooltip-content"]')].map((el) => el.textContent);
      return [...own, ...described, ...tooltips].filter(Boolean).join(" | ");
    },
    active,
    focusPanel: () => run(() => panel().focus()),
    editorFocused: () => view().dom.contains(active()),
    /// The reading view, or the scrolling element around it, and not the panel itself.
    readingFocused() {
      const md = reading();
      const el = active();
      if (!md || el === panel() || el === document.body) return false;
      if (el.querySelector(".cm-editor") || el.contains(maybeButton("Edit"))) return false;
      return el.contains(md) || md.contains(el);
    },
    async type(insert: string, at?: number) {
      const target = view();
      await run(() => {
        const from = at ?? target.state.doc.length;
        target.dispatch({
          changes: { from, insert },
          selection: { anchor: from + insert.length },
          userEvent: "input.type",
        });
      });
    },
    async replace(text: string) {
      const target = view();
      await run(() =>
        target.dispatch({ changes: { from: 0, to: target.state.doc.length, insert: text }, userEvent: "input.type" }),
      );
    },
    select: (anchor: number) => run(() => view().dispatch({ selection: { anchor } })),
    async leaderShiftM() {
      await keyDown({ key: " ", code: "Space", ctrlKey: true });
      await keyDown({ key: "M", code: "KeyM", shiftKey: true });
      await tick(50);
    },
    ctrlS: () => keyDown({ key: "s", code: "KeyS", ctrlKey: true }),
    undo: () => keyDown({ key: "z", code: "KeyZ", ctrlKey: true }),
    /// A key as the webview delivers it: unless a handler takes it, it lands in the focused editor.
    async typeKey(key: string) {
      const target = active();
      await run(() => {
        if (!fireEvent.keyDown(target, { key, code: `Key${key.toUpperCase()}` })) return;
        const dom = target.closest<HTMLElement>(".cm-editor");
        const editor = dom && EditorView.findFromDOM(dom);
        if (!editor) return;
        editor.dispatch({ ...editor.state.replaceSelection(key), userEvent: "input.type" });
      });
    },
    hold: (cmd: string, rel?: string) => fake.hold(cmd, rel === undefined ? undefined : disk.abs(rel)),
    called: (cmd: string) => fake.called(cmd),
    opened: fake.opened,
    copies: fake.copies,
    toasts: () => fakeToast.raised.map((t) => `${t.message} ${typeof t.description === "string" ? t.description : ""}`),
    liveToast: (message: string) => fakeToast.live.find((t) => t.message === message) ?? null,
    raisedToasts: (message: string) => fakeToast.raised.filter((t) => t.message === message),
    async closeTab(rel: string) {
      await run(() => appStore.set(rightPanel.closeTabAction, tabIdOf(disk.abs(rel))));
    },
    async activate(rel: string) {
      await run(() => appStore.set(rightPanel.activeTabIdAtom, tabIdOf(disk.abs(rel))));
      await tick(50);
    },
    /// Pins the note to the session and makes its writes report to the app, as the watcher does.
    async pin(sessionId: string, rel: string) {
      pins.set(sessionId, [...(pins.get(sessionId) ?? []), disk.abs(rel)]);
      await run(() =>
        appStore.set(pinnedNotes.pinnedNotesMapAtom, (prev) => ({ ...prev, [sessionId]: pins.get(sessionId)! })),
      );
      disk.onWrite = (path) => {
        setTimeout(() => {
          for (const [id, paths] of pins) {
            if (paths.includes(path)) fake.emit("vault:pinned-note-changed", { session_id: id, path });
          }
        }, WATCHER_MS);
      };
    },

    async mountApp() {
      const { App } = await import("@/App");
      mount(createElement(App));
      for (let i = 0; i < 50 && !fake.closeHandler; i += 1) await tick();
      if (!fake.closeHandler) throw new Error("App registered no close handler");
      await tick(50);
      await enter();
    },
    /// Resolves once the window is destroyed, or at once when the handler lets the close through.
    async quit() {
      const handler = fake.closeHandler!;
      const snapshot = () => ({ files: new Map(disk.files), copies: fake.copies.map((c) => ({ ...c })) });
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
    dispose() {
      leader.cancelLeaderPending();
      vi.clearAllTimers();
    },
  });
}

export type VaultNoteWorld = Awaited<ReturnType<typeof launch>>;
