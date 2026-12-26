// @vitest-environment happy-dom
import { act } from "react";
import { screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const destroyMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => false,
  destroy: destroyMock,
  focusActive: vi.fn(),
  writeToSession: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { paneIndexOf } from "@/lib/paneLayout";
import { appStore } from "@/stores/jotaiStore";
import {
  activeSessionIdAtom,
  expandedWorkspaceIdsAtom,
  paneLayoutAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Workspace,
} from "@/stores/workspace";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import {
  backend,
  click,
  dialog,
  dialogText,
  dialogsShown,
  enter,
  flush,
  focusDialog,
  mount,
  session,
  teardown,
  workspaceRow,
  type Backend,
  type Handler,
} from "@/test/workspaceDeleteHarness";

let seq = 0;
let server: Backend;

/// Ids are unique per call: what one test leaves in the app store must not reach the next.
function workspace(name: string, sessionNames: string[] = []): Workspace {
  seq += 1;
  const id = `wsa-${seq}`;
  return {
    id,
    name,
    repo_path: `/repo/${id}`,
    sessions: sessionNames.map((n) => session(`${id}-${n}`, id, n, false)),
    created_at: 1,
    is_git: true,
  };
}

function serve(visible: Workspace[], handlers: Record<string, Handler> = {}) {
  server = backend(visible, handlers);
  invokeMock.mockImplementation(server.invoke);
}

const running = (...ids: string[]): Record<string, Handler> => ({ cross_session_live_sessions: () => ids });

const failing = (message: string): Handler => () => {
  throw message;
};

async function askToArchive(id: string) {
  const button = workspaceRow(id)?.querySelector<HTMLElement>('[aria-label="Archive workspace"]');
  expect(button, "the workspace row offers Archive workspace").toBeTruthy();
  await click(button);
}

function dialogButton(label: string): HTMLElement {
  const found = Array.from(dialog()?.querySelectorAll("button") ?? []).find((b) =>
    b.textContent?.startsWith(label),
  );
  if (!found) throw new Error(`no "${label}" button in the dialog`);
  return found;
}

const listed = () => appStore.get(workspacesAtom).map((w) => w.id);
const tabs = () => appStore.get(sessionTabIdsAtom);
const destroyed = () => destroyMock.mock.calls.map(([id]) => id);

function archivedHeader(count: number): HTMLElement | undefined {
  return Array.from(document.querySelectorAll<HTMLElement>("[data-nav-item]")).find((el) =>
    new RegExp(`^\\s*Archived\\s*\\(${count}\\)\\s*$`).test(el.textContent ?? ""),
  );
}

async function openArchived(count: number) {
  const header = archivedHeader(count);
  expect(header, `the sidebar shows "Archived (${count})"`).toBeTruthy();
  await click(header);
}

const restoreButton = (name: string) => screen.queryByRole("button", { name: `Restore ${name}` });

function expectToast(message: string, description: string) {
  const toast = fakeToast.raised.find((t) => t.message === message);
  expect(toast, `toast "${message}"`).toBeDefined();
  expect(toast?.type).toBe("error");
  expect(String(toast?.description)).toContain(description);
}

beforeEach(() => {
  vi.useFakeTimers();
  resetFakeToast();
  destroyMock.mockClear();
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(activeSessionIdAtom, null);
});

afterEach(async () => {
  await teardown();
  vi.useRealTimers();
});

describe("Archive warns before it closes running sessions", () => {
  it("A workspace without running sessions archives at once", async () => {
    const w1 = workspace("api", ["s1"]);
    const w2 = workspace("web", ["s2"]);
    serve([w1, w2], running(w2.sessions[0].id));
    await mount([w1, w2]);

    await askToArchive(w1.id);

    expect(dialogsShown()).toBe(0);
    expect(server.argsOf("archive_workspace")).toEqual([{ workspaceId: w1.id }]);
    expect(listed()).toEqual([w2.id]);
    expect(workspaceRow(w1.id)).toBeNull();
  });

  it("Running sessions ask first", async () => {
    const w1 = workspace("api", ["fix", "docs"]);
    serve([w1], running(...w1.sessions.map((s) => s.id)));
    await mount([w1]);

    await askToArchive(w1.id);

    expect(dialog()).not.toBeNull();
    const text = dialogText();
    expect(text).toContain("Archive workspace?");
    for (const name of ["api", "fix", "docs"]) expect(text).toContain(name);
    expect(text).toContain(
      "Archiving closes these sessions. You can resume them after you restore the workspace.",
    );
    await focusDialog();
    await flush(1_000);
    await enter();
    expect(dialog(), "Enter does not confirm").not.toBeNull();
    expect(server.count("archive_workspace")).toBe(0);
  });

  it("Cancel keeps the workspace and its sessions", async () => {
    const w1 = workspace("api", ["s1"]);
    const [s1] = w1.sessions;
    serve([w1], running(s1.id));
    appStore.set(sessionTabIdsAtom, [s1.id]);
    await mount([w1]);
    await askToArchive(w1.id);
    await flush(1_000);

    await click(dialogButton("Cancel"));

    expect(dialog()).toBeNull();
    expect(listed()).toEqual([w1.id]);
    expect(tabs()).toEqual([s1.id]);
    expect(destroyed()).toEqual([]);
    expect(server.count("archive_workspace")).toBe(0);
  });

  it("Confirm closes the sessions of the workspace", async () => {
    const w1 = workspace("api", ["s1"]);
    const w2 = workspace("web", ["s2"]);
    const [s1, s2] = [w1.sessions[0], w2.sessions[0]];
    serve([w1, w2], running(s1.id, s2.id));
    appStore.set(sessionTabIdsAtom, [s1.id, s2.id]);
    appStore.set(activeSessionIdAtom, s1.id);
    await mount([w1, w2]);
    await askToArchive(w1.id);
    await flush(1_000);

    await click(dialogButton("Archive"));

    expect(server.argsOf("archive_workspace")).toEqual([{ workspaceId: w1.id }]);
    expect(listed()).toEqual([w2.id]);
    expect(destroyed()).toContain(s1.id);
    expect(destroyed()).not.toContain(s2.id);
    expect(tabs()).toEqual([s2.id]);
    expect(paneIndexOf(appStore.get(paneLayoutAtom), s1.id), "no pane keeps s1").toBeLessThan(0);
  });

  it("A session that starts during the dialog closes too", async () => {
    const w1 = workspace("api", ["s1"]);
    const [s1] = w1.sessions;
    const s3 = session(`${w1.id}-s3`, w1.id, "s3", false);
    serve([w1], running(s1.id));
    appStore.set(sessionTabIdsAtom, [s1.id]);
    await mount([w1]);
    await askToArchive(w1.id);
    await act(async () => {
      appStore.set(workspacesAtom, [{ ...w1, sessions: [s1, s3] }]);
      appStore.set(sessionTabIdsAtom, [s1.id, s3.id]);
    });
    await flush(1_000);

    await click(dialogButton("Archive"));

    expect(destroyed()).toContain(s3.id);
    expect(tabs()).toEqual([]);
  });

  it("A failed archive closes nothing", async () => {
    const w1 = workspace("api", ["s1"]);
    const [s1] = w1.sessions;
    serve([w1], { ...running(s1.id), archive_workspace: failing("disk full") });
    appStore.set(sessionTabIdsAtom, [s1.id]);
    await mount([w1]);
    await askToArchive(w1.id);
    await flush(1_000);

    await click(dialogButton("Archive"));

    expect(listed()).toEqual([w1.id]);
    expect(tabs()).toEqual([s1.id]);
    expect(destroyed()).toEqual([]);
    expectToast("Could not archive workspace", "disk full");
  });
});

describe("The Archived section lists and restores", () => {
  it("The section starts collapsed", async () => {
    const archived = [workspace("api"), workspace("web")];
    serve([], { get_archived_workspaces: () => archived });

    await mount([]);

    expect(archivedHeader(2), 'the sidebar shows "Archived (2)"').toBeTruthy();
    for (const name of ["api", "web"]) {
      expect(screen.queryByText(name)).toBeNull();
      expect(restoreButton(name)).toBeNull();
    }

    await openArchived(2);

    for (const name of ["api", "web"]) expect(restoreButton(name)).not.toBeNull();
  });

  it("No archived workspace, no section", async () => {
    const w1 = workspace("main");
    serve([w1], { get_archived_workspaces: () => [] });

    await mount([w1]);

    expect(document.body.textContent).not.toContain("Archived");
  });

  it("Restore brings the workspace back", async () => {
    const api = workspace("api", ["fix"]);
    serve([], { get_archived_workspaces: () => [api], restore_workspace: () => api });
    await mount([]);
    appStore.set(expandedWorkspaceIdsAtom, new Set([api.id]));
    await openArchived(1);

    await click(restoreButton("api"));

    expect(server.argsOf("restore_workspace")).toEqual([{ workspaceId: api.id }]);
    expect(listed()).toEqual([api.id]);
    expect(workspaceRow(api.id)).not.toBeNull();
    expect(screen.queryByText("fix")).not.toBeNull();
    expect(document.body.textContent).not.toContain("Archived");
  });

  it("Restore keeps the mark of a worktree that waits for its delete", async () => {
    const api = workspace("api", ["fix"]);
    const restored: Workspace = {
      ...api,
      sessions: [{ ...session(api.sessions[0].id, api.id, "fix"), worktree_pending_delete: true }],
    };
    serve([], { get_archived_workspaces: () => [api], restore_workspace: () => restored });
    await mount([]);
    appStore.set(expandedWorkspaceIdsAtom, new Set([api.id]));
    await openArchived(1);

    await click(restoreButton("api"));

    expect(appStore.get(workspacesAtom)[0]?.sessions[0].worktree_pending_delete).toBe(true);
    expect(screen.queryByText("Worktree partly deleted")).not.toBeNull();
  });

  it("A failed restore keeps the workspace archived", async () => {
    const api = workspace("api", ["fix"]);
    serve([], { get_archived_workspaces: () => [api], restore_workspace: failing("disk full") });
    await mount([]);
    await openArchived(1);

    await click(restoreButton("api"));

    expect(restoreButton("api")).not.toBeNull();
    expect(listed()).toEqual([]);
    expectToast("Could not restore workspace", "disk full");
  });
});
