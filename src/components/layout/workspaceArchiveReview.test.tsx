// @vitest-environment happy-dom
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

import { appStore } from "@/stores/jotaiStore";
import {
  activeSessionIdAtom,
  sessionTabIdsAtom,
  type Workspace,
} from "@/stores/workspace";
import { loadArchivedWorkspaces } from "@/stores/workspaceArchive";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import {
  backend,
  click,
  dialog,
  dialogText,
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

const failing = (message: string): Handler => () => {
  throw message;
};

async function askToArchive(id: string) {
  const button = workspaceRow(id)?.querySelector<HTMLElement>('[aria-label="Archive workspace"]');
  expect(button, "the workspace row offers Archive workspace").toBeTruthy();
  await click(button);
}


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

describe("Archive review round", () => {
  it("A session with only a live shell counts as running", async () => {
    const w1 = workspace("api", ["fix", "docs"]);
    const [fix] = w1.sessions;
    serve([w1], {
      list_aux_shells: (args) => (args?.sessionId === fix.id ? [`${fix.id}:aux`] : []),
    });
    await mount([w1]);

    await askToArchive(w1.id);

    expect(dialog()).not.toBeNull();
    expect(dialogText()).toContain("fix");
    expect(dialogText()).not.toContain("docs");
    expect(server.count("archive_workspace")).toBe(0);
  });

  it("A failed load of the archived list is reported", async () => {
    serve([], { get_archived_workspaces: failing("database is locked") });

    await loadArchivedWorkspaces();

    expectToast("Could not load archived workspaces", "database is locked");
  });
});
