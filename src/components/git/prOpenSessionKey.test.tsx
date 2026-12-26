// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PrViewer } from "@/components/git/PrViewer";
import { gitInfoMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";

const calls = vi.hoisted(() => [] as { cmd: string; args: Record<string, unknown> }[]);
const git = vi.hoisted(() => ({ branch: "main" }));

vi.mock("@/lib/tauri", () => ({
  invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
    calls.push({ cmd, args });
    if (cmd === "get_pr_diff") return "";
    if (cmd === "open_pr_branch_session") return new Promise(() => {});
    if (cmd === "get_session_git_info") {
      return { branch: git.branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 };
    }
    return null;
  },
  listen: async () => () => {},
  subscribe: () => () => {},
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => false,
  focusActive: () => {},
  destroy: () => {},
}));

function sessionOn(branch: string) {
  git.branch = branch;
  appStore.set(workspacesAtom, [
    {
      id: "w",
      name: "proj",
      repo_path: "/work/proj",
      created_at: 0,
      is_git: true,
      sessions: [
        {
          id: "s",
          name: "s",
          workspace_id: "w",
          worktree_path: "/work/s",
          worktree_branch: null,
          merge_target: null,
          status: "idle",
          created_at: 0,
          updated_at: 0,
        },
      ],
    },
  ]);
  appStore.set(activeSessionIdAtom, "s");
  appStore.set(gitInfoMapAtom, { s: { branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 } });
}

async function mountViewer(prNumber: number) {
  render(
    <Provider store={appStore}>
      <PrViewer
        data={{
          workspaceId: "w",
          prNumber,
          title: "Toast",
          state: "OPEN",
          url: `https://example.invalid/pr/${prNumber}`,
          baseRefName: "main",
          headRefName: "nergal/toast",
          updatedAt: "2026-12-26T00:00:00Z",
        }}
      />
    </Provider>,
  );
  await act(async () => {});
}

const requests = () => calls.filter((c) => c.cmd === "open_pr_branch_session").map((c) => c.args.prNumber);
const pressO = () => act(async () => void fireEvent.keyDown(document.body, { code: "KeyO", key: "o" }));

beforeEach(() => {
  calls.length = 0;
});

describe("O in the PR viewer", () => {
  it("The O key does nothing on an owned branch", async () => {
    sessionOn("nergal/toast");
    await mountViewer(13);

    expect(screen.queryByRole("button", { name: /Open session on branch/ })).toBeNull();

    await pressO();

    expect(requests()).toEqual([]);
  });

  it("The button is absent when the owner was not opened since the app started", async () => {
    sessionOn("nergal/toast");
    appStore.set(gitInfoMapAtom, {});

    await mountViewer(14);

    expect(screen.queryByRole("button", { name: /Open session on branch/ })).toBeNull();
  });

  it("The O key opens the session", async () => {
    sessionOn("main");
    await mountViewer(12);
    expect(screen.getByRole("button", { name: /Open session on branch/ })).toBeTruthy();

    await pressO();
    await pressO();

    expect(requests()).toEqual([12]);
  });
});
