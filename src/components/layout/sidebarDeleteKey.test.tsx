// @vitest-environment happy-dom
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => false,
  destroy: vi.fn(),
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  writeToSession: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { StashesChip } from "@/components/git/chips/StashesChip";
import { WorktreeGate } from "@/components/worktree/WorktreeGate";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { confirm } from "@/lib/confirm";
import { appStore } from "@/stores/jotaiStore";
import { cancelLeaderPending } from "@/stores/leader";
import { focusZoneAtom } from "@/stores/shortcuts";
import { worktreeRequestsAtom, type WorktreeRequestView } from "@/stores/worktreeGate";
import { resetFakeToast } from "@/test/fakeToast";
import {
  backend,
  closeDialogs,
  deferred,
  dialog,
  dialogsShown,
  flush,
  focusDialog,
  key,
  mount,
  nothingAtRisk,
  pressD,
  stubHover,
  teardown,
  workspace,
  type Backend,
  type Handler,
  type Preview,
} from "@/test/workspaceDeleteHarness";
import type { Workspace } from "@/stores/workspace";

let server: Backend;
let hover: (selector: string | null) => void;

function serve(workspaces: Workspace[], preview: Handler = () => nothingAtRisk()) {
  server = backend(workspaces, {
    workspace_delete_preview: preview,
    git_stash_list: () => [{ index: 0, message: "stash@{0}", branch: "main", age: "1m" }],
    git_stash_drop: () => null,
  });
  invokeMock.mockImplementation(server.invoke);
}

const row = (ws: Workspace) => `div[data-workspace-id="${ws.id}"]`;
const drops = () => server.count("git_stash_drop");
const checks = () => server.count("workspace_delete_preview");

async function mountWithStashes(ws: Workspace, shell?: (children: ReactNode) => ReactNode) {
  appStore.set(focusZoneAtom, "panel");
  const view = await mount([ws], <StashesChip sessionId={ws.sessions[0].id} />, shell);
  appStore.set(focusZoneAtom, "panel");
  await flush();
  return view;
}

/// Without this a count of 0 drops would also pass with a chip that never listens.
async function expectStashKeysStillWork() {
  hover(null);
  await closeDialogs();
  await flush(5_000);
  const before = drops();
  await pressD();
  await pressD();
  expect(drops() - before, "D twice outside a row drops the stash").toBe(1);
}

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  resetFakeToast();
  appStore.set(worktreeRequestsAtom, []);
  hover = stubHover();
});

afterEach(async () => {
  cancelLeaderPending();
  await teardown();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("D over a sidebar row", () => {
  it("D during the check stays out of the Git panel", async () => {
    const ws = workspace();
    const answer = deferred<Preview>();
    serve([ws], () => answer.promise);
    await mountWithStashes(ws);
    hover(row(ws));

    for (let i = 0; i < 3; i += 1) {
      await pressD();
      await flush(300);
    }
    answer.resolve(nothingAtRisk());
    await flush();

    expect(drops()).toBe(0);
    expect(checks()).toBe(1);
    expect(dialogsShown()).toBe(1);
    await expectStashKeysStillWork();
  });

  it("A held D stays out of the Git panel", async () => {
    const ws = workspace();
    serve([ws], () => new Promise((done) => setTimeout(() => done(nothingAtRisk()), 1_000)));
    await mountWithStashes(ws);
    hover(row(ws));

    await pressD();
    for (let at = 100; at <= 2_000; at += 100) {
      await flush(100);
      await pressD({ repeat: true });
    }

    expect(drops()).toBe(0);
    expect(checks()).toBe(1);
    expect(dialogsShown()).toBe(1);
    expect(dialog()).not.toBeNull();
    await expectStashKeysStillWork();
  });

  it("D over a row that cannot be deleted does nothing", async () => {
    const ws = workspace();
    const root = ws.sessions[0];
    const lone: Workspace = { ...ws, sessions: [root] };
    serve([lone]);
    const view = await mountWithStashes(lone);
    const sessionRow = `[data-nav-item][data-session-id="${root.id}"]`;
    expect(document.querySelector(sessionRow), "the session row is listed").not.toBeNull();

    hover(sessionRow);
    await pressD();
    await flush(500);
    await pressD();
    await view.collapse();
    appStore.set(focusZoneAtom, "panel");
    await flush(3_000);
    hover(`[data-collapsed-icon][data-session-id="${root.id}"]`);
    await pressD();
    await flush(500);
    await pressD();

    expect(drops()).toBe(0);
    expect(dialogsShown()).toBe(0);
    await expectStashKeysStillWork();
  });

  it("D over a row does not deny a worktree request", async () => {
    const ws = workspace();
    serve([ws]);
    const request: WorktreeRequestView = {
      id: "req-1",
      kind: { type: "create" },
      requesting_session: ws.sessions[0].id,
      workspace_id: ws.id,
      repo_path: "/repo",
      branch_name: "feature",
      prompt: "do the thing",
      agent: null,
      permission_preset: null,
      startup_command: null,
      allow_skip_in_cycle: false,
      created_at: 0,
      timeout_secs: 3600,
      resources: { worktree_count: 0, free_disk_bytes: 0, soft_cap: 5, over_soft_cap: false },
    };
    appStore.set(worktreeRequestsAtom, [request]);
    await mount([ws], <WorktreeGate />);
    const gate = document.querySelector<HTMLElement>("[data-focus-zone='worktree-gate']");
    expect(gate).not.toBeNull();
    gate?.focus();
    hover(row(ws));

    await pressD();

    const denials = () => server.calls.filter(([command]) => command.includes("deny")).length;
    expect(denials()).toBe(0);
    expect(appStore.get(worktreeRequestsAtom)).toHaveLength(1);
    expect(checks()).toBe(1);

    hover(null);
    await closeDialogs();
    gate?.focus();
    await pressD();
    expect(denials(), "D in the gate away from a row still denies").toBe(1);
  });

  it("The leader chord works over a row", async () => {
    const ws = workspace();
    serve([ws]);
    function Shell({ children }: { children: ReactNode }) {
      useKeyboardShortcuts();
      return <>{children}</>;
    }
    await mountWithStashes(ws, (children) => <Shell>{children}</Shell>);
    let toggles = 0;
    const count = () => {
      toggles += 1;
    };
    document.addEventListener("nergal:toggle-annotations-drawer", count);
    hover(row(ws));

    await key(" ", "Space", { ctrlKey: true });
    await pressD();
    document.removeEventListener("nergal:toggle-annotations-drawer", count);

    expect(toggles).toBe(1);
    expect(checks()).toBe(0);
    expect(dialogsShown()).toBe(0);
    expect(drops()).toBe(0);
  });

  it("D in the terminal is text", async () => {
    const ws = workspace();
    serve([ws]);
    await mount([ws]);
    const terminal = document.body.appendChild(document.createElement("textarea"));
    const received: string[] = [];
    terminal.addEventListener("keydown", (event) => received.push(event.key));
    terminal.focus();
    hover(row(ws));

    const event = await pressD();

    expect(received).toEqual(["d"]);
    expect(event.defaultPrevented).toBe(false);
    expect(checks()).toBe(0);
    expect(dialogsShown()).toBe(0);
    terminal.remove();
  });

  it("a D while the dialog shows does not reach the Git panel", async () => {
    const ws = workspace();
    serve([ws]);
    await mountWithStashes(ws);
    void confirm({ title: "Any question?" });
    await flush();
    await focusDialog();

    await pressD();
    await pressD();

    expect(drops()).toBe(0);
    expect(dialog()).not.toBeNull();
    await expectStashKeysStillWork();
  });
});
