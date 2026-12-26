import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { Provider } from "jotai";
import { expect } from "vitest";
import { Sidebar } from "@/components/layout/Sidebar";
import { callsOf, setHandlers, type Handler } from "@/test/agentPickerBackend";
import { appStore } from "@/stores/jotaiStore";
import { linearIssuesAtom, linearSyncStatusAtom, type IssueView } from "@/stores/linear";
import { notificationHistoryAtom } from "@/stores/notifications";
import { initialPaneLayout } from "@/lib/paneLayout";
import {
  activeSessionIdAtom,
  expandedWorkspaceIdsAtom,
  freshSessionsAtom,
  paneLayoutAtom,
  workspacesAtom,
  type Session,
  type Workspace,
} from "@/stores/workspace";

interface Hit {
  path: string;
  title: string;
  lineText: string;
}

export function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export function hit(path: string): Hit {
  const title = path.split("/").pop()!.replace(/\.md$/, "");
  return { path, title, lineText: title };
}

export function issue(n: number, title: string, id = `iss-${n}`): IssueView {
  return { id, identifier: `FRI-${n}`, teamId: "team", title, priority: 0, stale: false, labels: [] };
}

export function agent(id: string, presets: string[], allowSkip = false) {
  return {
    id,
    display_name: id,
    installed: true,
    version: null,
    permission_presets: presets,
    allow_skip_cycle_supported: allowSkip,
  };
}

export const CLAUDE = agent("claude-code", ["default", "plan", "accept-edits", "auto", "bypass"]);
export const CODEX = agent("codex", ["default", "accept-edits", "bypass"]);

export interface WorldOptions {
  agents?: unknown[];
  vault?: string | null | Promise<unknown>;
  linear?: "ok" | "no_key";
  /// Most recent first, as the mirror lists them.
  issues?: IssueView[];
  defaultPins?: string[];
  search?: (text: string) => Hit[] | Promise<Hit[]>;
  commands?: Record<string, Handler>;
}

let worlds = 0;

export function createWorld(options: WorldOptions = {}) {
  worlds += 1;
  const workspaceId = `ws-${worlds}-${Date.now()}`;
  const sessionId = `${workspaceId}-new`;
  let created = 0;
  const workspace = {
    id: workspaceId,
    name: "Project",
    repo_path: "/repo",
    is_git: false,
    sessions: [],
  } as unknown as Workspace;
  const vault = options.vault === undefined ? "/vault" : options.vault;
  const config = (root: string | null) => ({ vault_root: root, search_subdir: null, default_pinned_note_paths: [] });

  setHandlers({
    get_workspaces: () => [workspace],
    list_available_agents: () => options.agents ?? [CLAUDE, CODEX],
    resolve_default_agent: () => "claude-code",
    get_workspace_env_shell_suggestions: () => [],
    list_workspace_default_pins: () => ({}),
    get_tasks: () => [],
    get_obsidian_config: () => (vault instanceof Promise ? vault.then((v) => config(v as string)) : config(vault)),
    search: (args) => (options.search ?? (() => []))((args.query as { text: string }).text),
    create_session: (args): Session => ({
      id: (created += 1) === 1 ? sessionId : `${sessionId}-${created}`,
      name: args.name as string,
      workspace_id: workspaceId,
      worktree_path: null,
      worktree_branch: null,
      merge_target: null,
      status: "idle",
      created_at: 1,
      updated_at: 1,
      agent_id: (args.agentId as string | null) ?? "claude-code",
      pinned_note_paths: [...(options.defaultPins ?? [])],
      env_shells: [],
      active_linear_issue_id: null,
    }),
    ...options.commands,
  });

  appStore.set(workspacesAtom, []);
  appStore.set(expandedWorkspaceIdsAtom, null);
  appStore.set(paneLayoutAtom, initialPaneLayout());
  appStore.set(freshSessionsAtom, new Set<string>());
  appStore.set(notificationHistoryAtom, []);
  appStore.set(linearIssuesAtom, options.issues ?? []);
  appStore.set(linearSyncStatusAtom, {
    state: options.linear ?? "ok",
    selectedTeamIds: [],
    baselineDone: true,
    keyOnDisk: true,
  });

  render(
    <Provider store={appStore}>
      <Sidebar collapsed={false} />
    </Provider>,
  );
  const user = userEvent.setup();

  return {
    user,
    workspaceId,
    sessionId,
    openedSession: () =>
      appStore.get(workspacesAtom).flatMap((w) => w.sessions).find((s) => s.id === sessionId),
    activeSessionId: () => appStore.get(activeSessionIdAtom),
    panes: () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId),
    notices: () => appStore.get(notificationHistoryAtom),
    openPicker: () => openPicker(user),
    submitName: (name = "alpha") => submitName(user, name),
  };
}

async function submitName(user: UserEvent, name: string) {
  // A cancelled picker leaves the name input open with its text.
  let input = screen.queryByPlaceholderText("Session name...");
  if (!input) {
    await user.click(await screen.findByRole("button", { name: "New session" }));
    input = screen.getByPlaceholderText("Session name...");
  }
  await user.clear(input);
  await user.type(input, `${name}{Enter}`);
}

async function openPicker(user: UserEvent) {
  await submitName(user, "alpha");
  const dialog = await screen.findByRole("dialog");
  // The picker takes the focus one frame after it mounts; a key sent before that is lost.
  await waitFor(() => {
    expect(dialog.contains(document.activeElement)).toBe(true);
    expect((document.activeElement as HTMLElement).tagName).toBe("DIV");
  });
  await settle();
}

/// Lets resolved backend answers and the frame callbacks reach the screen.
export async function settle(ms = 20) {
  await act(() => new Promise<void>((r) => setTimeout(r, ms)));
}

export const notesSearch = () => screen.findByRole("combobox", { name: "Notes to pin" });
export const issueSearch = () => screen.findByRole("combobox", { name: "Linear issue" });
export const queryNotesSearch = () => screen.queryByRole("combobox", { name: "Notes to pin" });
export const queryIssueSearch = () => screen.queryByRole("combobox", { name: "Linear issue" });
export const picker = () => screen.queryByRole("dialog");
export const options = () => screen.queryAllByRole("option");
export const option = (name: RegExp) => screen.findByRole("option", { name });

/// A chip is whatever holds a pick's remove button.
export function chips(): string[] {
  const dialog = screen.queryByRole("dialog");
  if (!dialog) return [];
  return within(dialog)
    .queryAllByRole("button", { name: /^Remove (?!environment shell)/ })
    .map((b) => (b.parentElement?.textContent ?? "").replace(/\s+/g, " ").trim());
}

/// The debounce only fires once the typing stops, so a test waits for the request itself.
export async function searched(text: string) {
  await waitFor(() =>
    expect(callsOf("search").map((a) => (a.query as { text: string }).text)).toContain(text),
  );
  await settle();
}

export async function pickNote(user: UserEvent, text: string, name: RegExp) {
  await user.click(await notesSearch());
  await user.keyboard(text);
  await option(name);
  await user.keyboard("{Enter}");
}

export async function pickIssue(user: UserEvent, text: string, name: RegExp) {
  await user.click(await issueSearch());
  await user.keyboard(text);
  await option(name);
  await user.keyboard("{Enter}");
}
