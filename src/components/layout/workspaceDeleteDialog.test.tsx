// @vitest-environment happy-dom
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
  writeToSession: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { resetFakeToast } from "@/test/fakeToast";
import {
  askToRemove,
  atRisk,
  backend,
  click,
  deferred,
  dialog,
  dialogText,
  dialogsShown,
  enter,
  flush,
  FOCUS_MS,
  focusDialog,
  mount,
  nothingAtRisk,
  pressD,
  stubHover,
  teardown,
  undoToasts,
  workspace,
  workspaceRow,
  type Backend,
  type Handler,
  type Preview,
} from "@/test/workspaceDeleteHarness";
import type { Workspace } from "@/stores/workspace";

const GRACE_AND_SLACK_MS = 7_000;
const LOCK_MS = 700;

const TITLES = [
  "Uncommitted changes will be lost",
  "Commits on no branch will be lost",
  "Work in submodules will be lost",
  "Unchecked worktrees will be lost",
  "Branches that will be deleted",
];

let server: Backend;

function serve(ws: Workspace, preview: Handler, handlers: Record<string, Handler> = {}) {
  server = backend([ws], { workspace_delete_preview: preview, ...handlers });
  invokeMock.mockImplementation(server.invoke);
}

const answering = (preview: Preview) => () => preview;

/// The part of the dialog text between a title and the next one.
function section(title: string): string {
  const text = dialogText();
  const start = text.indexOf(title);
  expect(start, `no section "${title}" in: ${text}`).toBeGreaterThanOrEqual(0);
  const later = TITLES.map((t) => text.indexOf(t)).filter((at) => at > start);
  return text.slice(start + title.length, later.length ? Math.min(...later) : text.length);
}

const confirmButton = () =>
  Array.from(dialog()?.querySelectorAll("button") ?? []).find((b) => b.textContent?.startsWith("Remove"));
const cancelButton = () =>
  Array.from(dialog()?.querySelectorAll("button") ?? []).find((b) => b.textContent?.startsWith("Cancel"));

const checking = (id: string) => {
  const row = workspaceRow(id);
  return Boolean(
    row?.querySelector('[aria-label="Checking worktrees"]') || row?.textContent?.includes("Checking worktrees"),
  );
};

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  resetFakeToast();
});

afterEach(async () => {
  await teardown();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("the workspace delete dialog", () => {
  it("The dialog names worktrees and branches", async () => {
    const ws = workspace("project");
    serve(
      ws,
      answering({ at_risk: [atRisk("s1", "docs", "docs-folder")], branches: ["nergal/api"] }),
    );
    await mount([ws]);

    await askToRemove(ws.id);

    expect(server.argsOf("workspace_delete_preview")).toEqual([{ workspaceId: ws.id }]);
    expect(section("Uncommitted changes will be lost")).toContain("docs");
    expect(section("Uncommitted changes will be lost")).toContain("docs-folder");
    expect(section("Branches that will be deleted")).toContain("nergal/api");
    expect(dialogText()).not.toContain("nergal/docs");
    expect(dialogText()).not.toContain("nergal/ui");
    expect(dialogText()).not.toContain("Commits on no branch will be lost");
  });

  it("Each kind of loss has its own title", async () => {
    const ws = workspace();
    serve(
      ws,
      answering({
        at_risk: [
          atRisk("s4", "s4", "folder-4", "unreadable"),
          atRisk("s3", "s3", "folder-3", "submodule"),
          atRisk("s1", "s1", "folder-1", "uncommitted"),
          atRisk("s2", "s2", "folder-2", "detached_commits"),
        ],
        branches: ["nergal/s5"],
      }),
    );
    await mount([ws]);

    await askToRemove(ws.id);

    const positions = TITLES.map((title) => dialogText().indexOf(title));
    expect(positions.every((at) => at >= 0), dialogText()).toBe(true);
    expect(positions).toEqual([...positions].sort((a, b) => a - b));
    for (const [index, entry] of ["s1", "s2", "s3", "s4", "nergal/s5"].entries()) {
      expect(section(TITLES[index]), TITLES[index]).toContain(entry);
    }
    expect(section(TITLES[0])).not.toContain("folder-2");
  });

  it("Names in the workspace dialog are literal text", async () => {
    const name = (n: number) => `<img/src=x/onerror=alert(${n})>`;
    const ws = workspace(name(1));
    serve(ws, answering({ at_risk: [atRisk("s1", name(2), name(3))], branches: [name(4)] }));
    await mount([ws]);

    await askToRemove(ws.id);

    for (const n of [1, 2, 3, 4]) expect(dialogText()).toContain(name(n));
    expect(dialog()?.querySelectorAll("img")).toHaveLength(0);
  });

  it.each(["fails", "gives no answer"])("The check of the worktrees fails", async (how) => {
    const ws = workspace();
    serve(ws, () =>
      how === "fails" ? Promise.reject(new Error("disk")) : new Promise<never>(() => {}),
    );
    await mount([ws]);

    await askToRemove(ws.id);
    if (how === "gives no answer") {
      await flush(9_999);
      expect(dialog(), "no dialog before the 10 s limit").toBeNull();
      await flush(1);
    }

    expect(dialogText()).toContain("Nergal could not check the worktrees");
    await flush(LOCK_MS);
    await enter();
    expect(dialog(), "plain Enter deletes nothing").not.toBeNull();
    expect(undoToasts()).toHaveLength(0);
    await enter({ ctrlKey: true });
    expect(dialog()).toBeNull();
    await flush(GRACE_AND_SLACK_MS);
    expect(server.argsOf("delete_workspace")).toEqual([
      { workspaceId: ws.id, acceptedLossSessionIds: [] },
    ]);
  });

  it("Asking twice shows one dialog", async () => {
    const ws = workspace();
    const answer = deferred<Preview>();
    serve(ws, () => answer.promise);
    const hover = stubHover();
    await mount([ws]);

    await askToRemove(ws.id);
    await askToRemove(ws.id);
    hover(`div[data-workspace-id="${ws.id}"]`);
    await pressD();
    answer.resolve(nothingAtRisk());
    await flush();
    await askToRemove(ws.id);
    await pressD();
    await click(cancelButton());
    await flush(1_000);

    expect(server.count("workspace_delete_preview")).toBe(1);
    expect(dialogsShown()).toBe(1);
    expect(dialog()).toBeNull();
  });

  it("The sidebar shows the check", async () => {
    const ws = workspace();
    serve(ws, () => new Promise((done) => setTimeout(() => done(nothingAtRisk()), 3_000)));
    await mount([ws]);
    expect(checking(ws.id)).toBe(false);

    await askToRemove(ws.id);
    expect(checking(ws.id), "during the check").toBe(true);
    await flush(2_999);
    expect(checking(ws.id), "just before the answer").toBe(true);
    expect(dialog()).toBeNull();
    await flush(1);

    expect(dialog()).not.toBeNull();
    expect(checking(ws.id), "after the dialog shows").toBe(false);
  });

  it("the row is gone from the sidebar only after the dialog is confirmed", async () => {
    const ws = workspace();
    serve(ws, answering({ at_risk: [atRisk("s1", "docs", "docs")], branches: [] }));
    await mount([ws]);

    await askToRemove(ws.id);
    await flush(LOCK_MS);
    expect(workspaceRow(ws.id)).not.toBeNull();
    await click(confirmButton());

    expect(workspaceRow(ws.id)).toBeNull();
    await flush(GRACE_AND_SLACK_MS);
    expect(server.argsOf("delete_workspace")).toEqual([
      { workspaceId: ws.id, acceptedLossSessionIds: ["s1"] },
    ]);
  });
});

describe("Enter in the workspace delete dialog", () => {
  it("Enter does not delete a workspace with uncommitted changes", async () => {
    const ws = workspace();
    serve(ws, answering({ at_risk: [atRisk("s1", "docs", "docs")], branches: [] }));
    await mount([ws]);

    await askToRemove(ws.id);
    expect(section("Uncommitted changes will be lost")).toContain("docs");
    await flush(LOCK_MS);
    await enter();

    expect(dialog()).not.toBeNull();
    expect(workspaceRow(ws.id)).not.toBeNull();
    await enter({ ctrlKey: true });
    expect(dialog()).toBeNull();
    expect(undoToasts()).toHaveLength(1);
  });

  it("Enter confirms when no work would be lost", async () => {
    const ws = workspace();
    serve(ws, answering(nothingAtRisk(["nergal/api"])));
    await mount([ws]);

    await askToRemove(ws.id);
    expect(section("Branches that will be deleted")).toContain("nergal/api");
    await focusDialog();
    await flush(LOCK_MS - FOCUS_MS - 1);
    await enter();
    await click(confirmButton());
    expect(dialog(), "locked for the first 700 ms").not.toBeNull();
    expect(undoToasts()).toHaveLength(0);
    await flush(1);
    await enter();

    expect(dialog()).toBeNull();
    expect(undoToasts()).toHaveLength(1);
  });

  it("Typing in the terminal does not confirm a late dialog", async () => {
    const ws = workspace();
    serve(ws, () => new Promise((done) => setTimeout(() => done(nothingAtRisk()), 3_000)));
    await mount([ws]);
    const terminal = document.body.appendChild(document.createElement("textarea"));
    terminal.focus();

    await askToRemove(ws.id);
    await flush(2_900);
    await enter();
    await flush(100);
    expect(dialog()).not.toBeNull();
    await focusDialog();
    // Time since the dialog showed; the key stays down until 1000 ms.
    for (let at = FOCUS_MS + 50; at <= 1_000; at += 50) {
      await flush(50);
      await enter({ repeat: at !== 200 });
    }

    expect(dialog()).not.toBeNull();
    expect(workspaceRow(ws.id)).not.toBeNull();
    expect(undoToasts()).toHaveLength(0);
    terminal.remove();
  });
});
