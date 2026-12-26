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
  dialog,
  dialogText,
  enter,
  flush,
  mount,
  teardown,
  workspace,
  type Backend,
  type Handler,
} from "@/test/workspaceDeleteHarness";
import type { Workspace } from "@/stores/workspace";

const GRACE_AND_SLACK_MS = 7_000;
const LOCK_MS = 700;

let server: Backend;

function serve(ws: Workspace, preview: Handler) {
  server = backend([ws], { workspace_delete_preview: preview });
  invokeMock.mockImplementation(server.invoke);
}

/// The text of the list that follows a title.
function entries(title: string): string {
  const heading = Array.from(dialog()?.querySelectorAll("p") ?? []).find((p) => p.textContent === title);
  expect(heading, `no section "${title}" in: ${dialogText()}`).toBeDefined();
  return heading?.nextElementSibling?.textContent ?? "";
}

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  resetFakeToast();
});

afterEach(async () => {
  await teardown();
  vi.useRealTimers();
});

describe("the workspace delete dialog after review round 1", () => {
  it("A worktree with two kinds of loss is listed under both", async () => {
    const ws = workspace();
    serve(ws, () => ({
      at_risk: [
        atRisk("s-docs", "docs", "docs", "uncommitted"),
        atRisk("s-docs", "docs", "docs", "detached_commits"),
        atRisk("s-ui", "ui", "ui", "uncommitted"),
        atRisk("s-ui", "ui", "ui", "submodule"),
      ],
      branches: [],
    }));
    await mount([ws]);

    await askToRemove(ws.id);

    expect(entries("Uncommitted changes will be lost")).toContain("docs");
    expect(entries("Uncommitted changes will be lost")).toContain("ui");
    expect(entries("Commits on no branch will be lost")).toContain("docs");
    expect(entries("Work in submodules will be lost")).toContain("ui");
    await flush(LOCK_MS);
    await enter({ ctrlKey: true });
    await flush(GRACE_AND_SLACK_MS);
    expect(server.argsOf("delete_workspace")).toEqual([
      { workspaceId: ws.id, acceptedLossSessionIds: ["s-docs", "s-ui"] },
    ]);
  });

  it("a failed check does not say that the worktrees will be removed", async () => {
    const ws = workspace();
    serve(ws, () => Promise.reject(new Error("disk")));
    await mount([ws]);

    await askToRemove(ws.id);

    expect(dialogText()).toContain("Nergal could not check the worktrees");
    expect(dialogText()).toContain("2 sessions");
    expect(dialogText()).not.toContain("worktrees will be removed");
  });
});
