import { createElement, type ReactNode } from "react";
import { act, fireEvent, render, within } from "@testing-library/react";
import { vi } from "vitest";
import { fake } from "./fakeFileBackend";
import { fakeToast, resetFakeToast } from "./fakeToast";
import { createSpecDisk } from "./specDisk";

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

vi.mock("@tauri-apps/api/core", async (importOriginal) => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    ...(await importOriginal<object>()),
    invoke: (cmd: string, args?: Record<string, unknown>) => backend.invoke(cmd, args),
  };
});
vi.mock("@/lib/confirm", () => ({ confirm: async () => true }));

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
  /// Each session gets its own copy of the files, as two worktrees do.
  sessions?: string[];
}

export async function launch(
  files: Record<string, string> = { "demo/proposal.md": "# Why" },
  { sessions = ["A"] }: LaunchOptions = {},
) {
  vi.useRealTimers();
  vi.resetModules();
  muteSelectionChange();
  localStorage.clear();
  fake.reset();
  resetFakeToast();
  document.documentElement.dataset.theme = "v1-light";
  const disk = createSpecDisk(files, sessions);
  const cleanups: { sessionId: unknown; files: Map<string, string> }[] = [];

  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    ...disk.handlers,
    obsidian_watch_templates: () => [],
    get_annotations: () => [],
    list_available_agents: () => [],
    delete_session: () => [],
    get_workspaces: () => [],
    cleanup_merged_session: ({ sessionId }) => {
      cleanups.push({ sessionId, files: new Map(disk.disk) });
      return { deleted: true, warnings: [], archived_plans_path: null };
    },
  };
  for (const [cmd, handler] of Object.entries(handlers)) fake.handlers.set(cmd, handler);

  const [
    { EditorView },
    { Provider },
    { appStore },
    rightPanel,
    workspace,
    shortcuts,
    annotations,
    pendingDeletes,
    git,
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
    import("@/stores/annotations"),
    import("@/stores/pendingDeletes"),
    import("@/stores/git"),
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
    worktree_path: `/work/proj/.worktrees/${id}`,
    worktree_branch: null,
    merge_target: null,
    status: "idle" as const,
    created_at: 0,
    updated_at: 0,
  });

  function Shell() {
    useKeyboardShortcuts();
    return createElement(TooltipProvider, { delay: 0 }, createElement(RightPanel, { collapsed: false }));
  }

  async function enter() {
    await run(() => {
      appStore.set(workspace.workspacesAtom, [
        {
          id: "w1",
          name: "proj",
          repo_path: "/work/proj",
          sessions: sessions.map(session),
          created_at: 0,
          is_git: true,
        },
      ]);
      appStore.set(workspace.activeSessionIdAtom, sessions[0]);
      appStore.set(shortcuts.focusZoneAtom, "panel");
    });
  }

  const zone = () => document.querySelector<HTMLElement>("[data-focus-zone='panel']");
  const panel = () => {
    const found = zone();
    if (!found) throw new Error("no panel on screen");
    return found;
  };
  const inPanel = <T extends Element>(selector: string) =>
    [...(zone()?.querySelectorAll<T>(selector) ?? [])].find(visible) ?? null;
  const reading = () => inPanel<HTMLElement>("[data-markdown-view]");
  const maybeView = () => {
    const el = inPanel<HTMLElement>(".cm-editor");
    return el ? EditorView.findFromDOM(el) : null;
  };
  const view = () => {
    const found = maybeView();
    if (!found) throw new Error("the editor of the artifact is not on screen");
    return found;
  };
  const maybeButton = (name: string | RegExp) => within(panel()).queryByRole("button", { name });
  const button = (name: string | RegExp) => {
    const found = maybeButton(name);
    if (!found) throw new Error(`no button ${String(name)} in the spec panel`);
    return found;
  };
  const click = async (found: HTMLElement) => {
    await run(() => {
      // happy-dom never moves the focus on a press; a browser does unless the press is cancelled.
      if (fireEvent.mouseDown(found)) found.focus();
      fireEvent.mouseUp(found);
      fireEvent.click(found);
    });
  };
  /// The buttons of the annotation toolbar have no name, only their icon.
  const iconButton = (icon: string) =>
    zone()?.querySelector(`button > svg.lucide-${icon}`)?.parentElement ?? null;

  const active = () => document.activeElement as HTMLElement;
  const keyDown = (init: KeyboardEventInit) => run(() => void fireEvent.keyDown(active() ?? document.body, init));

  mount(createElement(Shell));
  await enter();

  /// Opens the tab of a change, as the list of changes does; `spec` opens one spec of it.
  async function openChange(changeName: string, spec?: string) {
    await run(() =>
      appStore.set(rightPanel.openTabAction, {
        tab: {
          id: spec ? `spec-${changeName}-${spec}` : `spec-${changeName}`,
          type: "spec",
          label: changeName,
          data: { changeName, specPath: spec },
        },
      }),
    );
    await tick(50);
    await tick(50);
  }

  return Object.assign(disk, {
    appStore,
    rightPanel,
    workspace,
    annotationStores: annotations,
    cleanups,
    tick,
    run,
    mount,
    panel,
    reading,
    openChange,
    keyDown,
    click,
    button,
    press: (name: string | RegExp) => click(button(name)),
    hasButton: (name: string | RegExp) => maybeButton(name) !== null,
    choose: async (label: string) => {
      await click(button(new RegExp(`^${label}`)));
      await tick(50);
    },
    tabText: (label: string) => button(new RegExp(`^${label}`)).textContent,
    screen: () => zone()?.textContent ?? "",
    heading: () => reading()?.querySelector("h1")?.textContent ?? null,
    view,
    hasEditor: () => maybeView() !== null,
    text: () => view().state.doc.toString(),
    selected: () => view().state.sliceDoc(view().state.selection.main.from, view().state.selection.main.to),
    edit: () => click(button("Edit")),
    editPressed: () => button("Edit").getAttribute("aria-pressed"),
    editDisabled: () => {
      const found = button("Edit") as HTMLButtonElement;
      return found.disabled || found.getAttribute("aria-disabled") === "true";
    },
    active,
    focusPanel: () => run(() => panel().focus()),
    editorFocused: () => view().dom.contains(active()),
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
    async leaderShiftM() {
      await keyDown({ key: " ", code: "Space", ctrlKey: true });
      await keyDown({ key: "M", code: "KeyM", shiftKey: true });
      await tick(50);
    },
    async toggleAnnotationKey() {
      await keyDown({ key: "H", code: "KeyH", ctrlKey: true, shiftKey: true });
      await tick(50);
    },
    annotateButton: () => iconButton("highlighter"),
    async annotate() {
      const found = iconButton("highlighter");
      if (!found) throw new Error("no Annotate button in the spec panel");
      await click(found as HTMLElement);
      await tick(50);
    },
    // The tooltip trigger is a button around the button, so the name matches twice.
    annotating: () => within(panel()).queryAllByRole("button", { name: "Send to Agent" }).length > 0,
    async pressIcon(icon: "message-square" | "trash2" | "trash-2") {
      const found = iconButton(icon) ?? (icon === "trash2" ? iconButton("trash-2") : null);
      if (!found) throw new Error(`no ${icon} button in the annotation toolbar`);
      await click(found as HTMLElement);
      await tick(50);
    },
    globalInput: () => inPanel<HTMLTextAreaElement>("textarea[placeholder^='General comment']"),
    async globalComment(content: string) {
      await this.pressIcon("message-square");
      const input = this.globalInput();
      if (!input) throw new Error("no global comment input");
      await run(() => void fireEvent.change(input, { target: { value: content } }));
      await run(() => void fireEvent.keyDown(input, { key: "Enter", code: "Enter", ctrlKey: true }));
      await tick(50);
    },
    /// An annotation that is already stored when the artifact shows.
    stored(specKey: string) {
      disk.annotations.set(specKey, [
        { id: "ann-1", ann_type: "comment", target: "[global]", content: "why", start_meta: "{}", end_meta: "{}" },
      ]);
    },
    /// What the refresh of an annotation added through `nergal ctl` leaves behind.
    async annotatedByAgent(specKey: string) {
      this.stored(specKey);
      await run(() =>
        appStore.set(annotations.specAnnotationMapAtom, (prev) => ({
          ...prev,
          [specKey]: [
            {
              id: "ann-1",
              type: "comment",
              target: "[global]",
              content: "why",
              startMeta: { parentTagName: "", parentIndex: 0, textOffset: 0 },
              endMeta: { parentTagName: "", parentIndex: 0, textOffset: 0 },
            },
          ],
        })),
      );
    },
    hold: (cmd: string) => fake.hold(cmd),
    called: (cmd: string) => fake.called(cmd),
    copies: fake.copies,
    toasts: () => fakeToast.raised.map((t) => `${t.message} ${typeof t.description === "string" ? t.description : ""}`),
    async switchSession(id: string) {
      await run(() => appStore.set(workspace.activeSessionIdAtom, id));
      await tick(50);
    },
    /// The delete with its grace window, run to its end.
    async deleteSession(id: string) {
      await run(() => appStore.set(pendingDeletes.deleteSessionWithGraceAction, session(id)));
      await tick(15_000);
    },
    async cleanupMerged(id: string) {
      let done = false;
      await run(() => void git.cleanupMergedSession(id).then(() => (done = true)));
      for (let ms = 0; !done && ms < 5_000; ms += 100) await tick(100);
      if (!done) throw new Error("the cleanup did not finish");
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
      const snapshot = () => ({ files: new Map(disk.disk), copies: fake.copies.map((c) => ({ ...c })) });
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

export type SpecArtifactWorld = Awaited<ReturnType<typeof launch>>;
