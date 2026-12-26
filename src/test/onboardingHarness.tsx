import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider, useAtom, useAtomValue } from "jotai";
import { expect, vi } from "vitest";
import { backend, resetBackend } from "./onboardingTauri";
import { fakeToast, resetFakeToast } from "./fakeToast";

export { backend, fakeToast };

// Every launch loads the app modules anew, which can pass the default 5 s on a loaded machine.
vi.setConfig({ testTimeout: 20_000 });

export const SECTION_TITLE_COUNT = 21;

export function resetWorld(): void {
  localStorage.clear();
  resetBackend();
  resetFakeToast();
}

interface LaunchOptions {
  /// `null` launches without any session.
  agentId?: string | null;
  keyboard?: boolean;
  palette?: boolean;
  topBar?: boolean;
  filesChip?: boolean;
  scratchpad?: boolean;
  wizard?: boolean;
}

/// Loads the app modules anew, so module-level state starts as after a restart.
export async function launch(options: LaunchOptions = {}) {
  vi.resetModules();
  const { appStore } = await import("@/stores/jotaiStore");
  const config = await import("@/stores/config");
  const workspace = await import("@/stores/workspace");
  const shortcuts = await import("@/stores/shortcuts");
  const paneLayout = await import("@/lib/paneLayout");
  const { SettingsPanel } = await import("@/components/settings/SettingsPanel");
  const hook = options.keyboard ? await import("@/hooks/useKeyboardShortcuts") : null;
  const palette = options.palette ? await import("@/components/command/CommandPalette") : null;
  const topBar = options.topBar ? await import("@/components/layout/TopBar") : null;
  const files = options.filesChip ? await import("@/components/git/chips/FilesChip") : null;
  const pad = options.scratchpad ? await import("@/components/scratchpad/ScratchpadPanel") : null;
  const wizard = options.wizard ? await import("@/components/setup/HooksSetupDialog") : null;

  const agentId = options.agentId === undefined ? "claude-code" : options.agentId;
  if (agentId !== null) {
    appStore.set(workspace.workspacesAtom, [
      {
        id: "w1",
        name: "repo",
        repo_path: "/repo",
        created_at: 0,
        is_git: true,
        sessions: [
          {
            id: "s1",
            name: "one",
            workspace_id: "w1",
            worktree_path: null,
            worktree_branch: null,
            merge_target: null,
            status: "idle",
            created_at: 0,
            updated_at: 0,
            agent_id: agentId,
          },
        ],
      },
    ]);
    appStore.set(workspace.activeSessionIdAtom, "s1");
    appStore.set(workspace.sessionTabIdsAtom, ["s1"]);
  }
  (globalThis as { __focusedPaneKey?: () => string | null }).__focusedPaneKey = () =>
    paneLayout.focusedPaneKey(appStore.get(workspace.paneLayoutAtom));

  function Terminals() {
    const layout = useAtomValue(workspace.paneLayoutAtom);
    return (
      <>
        <div data-focus-zone="terminal">
          {layout.panes.map((pane) => {
            const key = paneLayout.isShellPane(pane) ? `free:${pane.shellId}` : (pane.sessionId ?? "empty");
            const paneKey = paneLayout.focusedPaneKey({ ...layout, focusedIndex: layout.panes.indexOf(pane) });
            return <textarea key={pane.id} aria-label={key} data-test-terminal={paneKey ?? "empty"} />;
          })}
        </div>
        <div data-focus-zone="quake">
          <textarea aria-label="quake" data-test-terminal="quake" />
        </div>
      </>
    );
  }

  function App() {
    const [open, setOpen] = useAtom(config.settingsOpenAtom);
    hook?.useKeyboardShortcuts();
    return (
      <>
        <Terminals />
        {palette && <palette.CommandPalette />}
        {topBar && <topBar.TopBar onOpenSettings={() => setOpen(true)} />}
        {files && <files.FilesChip sessionId="s1" ahead={0} />}
        {pad && <pad.ScratchpadPanel />}
        {wizard && <wizard.HooksSetupDialog />}
        <SettingsPanel open={open} onOpenChange={setOpen} />
      </>
    );
  }

  const view = render(
    <Provider store={appStore}>
      <App />
    </Provider>,
  );
  const user = userEvent.setup();
  return { appStore, config, workspace, shortcuts, view, user };
}

export type World = Awaited<ReturnType<typeof launch>>;

export async function sectionShown(): Promise<void> {
  await waitFor(() =>
    expect(screen.queryByText(/^\d+ of 21 done$/), "Getting started is rendered").not.toBeNull(),
  );
}

export async function openGettingStarted(world: World): Promise<void> {
  act(() => {
    world.appStore.set(world.config.settingsSectionRequestAtom, "getting-started");
    world.appStore.set(world.config.settingsOpenAtom, true);
  });
  await sectionShown();
}

export function settingsDialog(): HTMLElement | null {
  const open = [...document.querySelectorAll<HTMLElement>('[data-slot="dialog-content"]')];
  return open.find((d) => within(d).queryByText("Configure paths and preferences.", { exact: false })) ?? null;
}

export async function closeSettings(world: World): Promise<void> {
  act(() => world.appStore.set(world.config.settingsOpenAtom, false));
  await waitFor(() => expect(settingsDialog()).toBeNull());
}

export function activeSection(): string | null {
  return document.querySelector('[data-section-id][data-active="true"]')?.getAttribute("data-section-id") ?? null;
}

function rows(): HTMLElement[] {
  return screen.queryAllByRole("checkbox", { name: /^Done/ }).map((box) => {
    let row: HTMLElement = box;
    while (row.parentElement && row.parentElement.querySelectorAll('input[type="checkbox"]').length === 1) {
      row = row.parentElement;
    }
    return row;
  });
}

function hasTitle(row: HTMLElement, title: string): boolean {
  return [...row.querySelectorAll("*")].some((node) => node.textContent === title);
}

export function row(title: string): HTMLElement {
  const found = rows().find((r) => hasTitle(r, title));
  expect(found, `the checklist has the item ${title}`).toBeDefined();
  return found!;
}

export function doneBox(title: string): HTMLInputElement {
  return within(row(title)).getByRole("checkbox", { name: /^Done/ }) as HTMLInputElement;
}

export function tryButton(title: string): HTMLButtonElement {
  return within(row(title)).getByRole("button", { name: "Try it" }) as HTMLButtonElement;
}

/// The key chips of an item, a chord as two chips joined by a space.
export function chips(title: string): string {
  return [...row(title).querySelectorAll("kbd")].map((k) => k.textContent).join(" ");
}

export function expectDone(count: number, titles: string[]): void {
  expect(screen.queryByText(`${count} of 21 done`), `the count is ${count} of 21 done`).not.toBeNull();
  for (const title of titles) expect(doneBox(title).checked, `${title} is done`).toBe(true);
}

export function press(code: string, modifiers: { ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean } = {}): void {
  fireEvent.keyDown(window, { code, ...modifiers });
}

export function writes() {
  return backend.calls.filter((c) => /^(terminal_paste|write_to_session_pty|terminal_input|terminal_write)/.test(c.command));
}
