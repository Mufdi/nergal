// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PrsChip } from "@/components/git/chips/PrsChip";
import { activePrInChipMapAtom, gitInfoMapAtom, prsCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { finalizeSessionCloseAction, softCloseSessionAction } from "@/stores/sessionTabs";
import { focusZoneAtom } from "@/stores/shortcuts";
import {
  activeSessionIdAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
} from "@/stores/workspace";
import { closeZenModeAtom, prZenAtom } from "@/stores/zenMode";

const backend = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  branches: {} as Record<string, string>,
}));

vi.mock("@/lib/tauri", () => ({
  invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
    backend.calls.push({ cmd, args });
    if (cmd === "get_session_git_info") {
      const branch = backend.branches[args.sessionId as string] ?? "main";
      return { branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 };
    }
    if (cmd === "open_pr_branch_session") return new Promise(() => {});
    return undefined;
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

const BRANCHES: Record<number, string> = { 12: "nergal/toast", 13: "nergal/search" };

let run = 0;
let ws = "";

const sid = (name: string) => `${name}-fix-${run}`;

function session(name: string): Session {
  return {
    id: sid(name),
    name,
    workspace_id: ws,
    worktree_path: `/work/${name}`,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: 0,
  };
}

function prCache(numbers: number[]) {
  return {
    [ws]: {
      fetchedAt: Date.now(),
      data: numbers.map((number) => ({
        number,
        title: `PR ${number}`,
        state: "OPEN",
        url: `https://example.invalid/pr/${number}`,
        base_ref_name: "main",
        head_ref_name: BRANCHES[number],
        updated_at: "2026-12-26T00:00:00Z",
      })),
    },
  };
}

/// The first session is the active one.
async function mountList(prs: number[], sessions: [string, string][]) {
  for (const [name, branch] of sessions) {
    backend.branches[sid(name)] = branch;
    appStore.set(gitInfoMapAtom, (prev) => ({
      ...prev,
      [sid(name)]: { branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 },
    }));
  }
  appStore.set(workspacesAtom, [
    {
      id: ws,
      name: ws,
      repo_path: `/work/${ws}`,
      sessions: sessions.map(([name]) => session(name)),
      created_at: 0,
      is_git: true,
    },
  ]);
  appStore.set(sessionTabIdsAtom, sessions.map(([name]) => sid(name)));
  appStore.set(activeSessionIdAtom, sid(sessions[0][0]));
  appStore.set(prsCacheMapAtom, prCache(prs));
  render(
    <Provider store={appStore}>
      <PrsChip sessionId={sid(sessions[0][0])} workspaceId={ws} />
    </Provider>,
  );
  await act(async () => {});
}

async function press(code: string) {
  await act(async () => void fireEvent.keyDown(document.body, { code }));
}

const row = (number: number) => screen.getByText(`#${number}`).closest("button") as HTMLButtonElement;
const label = (number: number) => within(row(number)).queryByText("No session");
const requested = () =>
  backend.calls.filter((c) => c.cmd === "open_pr_branch_session").map((c) => c.args.prNumber);
const readsOf = (name: string) =>
  backend.calls.filter((c) => c.cmd === "get_session_git_info" && c.args.sessionId === sid(name)).length;

beforeEach(() => {
  run += 1;
  ws = `fix-${run}`;
  backend.calls.length = 0;
  backend.branches = {};
  appStore.set(closeZenModeAtom);
  appStore.set(focusZoneAtom, "panel");
  appStore.set(activePrInChipMapAtom, {});
});

afterEach(() => {
  cleanup();
});

describe("the PR list after the adversarial review", () => {
  it("The list reads the branches again after the full view", async () => {
    await mountList([12], [["S0", "main"], ["S1", "nergal/toast"]]);
    await act(async () => {
      document.dispatchEvent(new CustomEvent("nergal:expand-zen-pr", { detail: { workspaceId: ws } }));
    });
    expect(appStore.get(prZenAtom)?.prNumber).toBe(12);
    backend.calls.length = 0;

    await act(async () => appStore.set(closeZenModeAtom));

    expect(readsOf("S1")).toBe(1);
  });

  it("Closing the tab of the owner keeps the ownership", async () => {
    await mountList([12], [["S0", "main"], ["S1", "nergal/toast"]]);
    expect(label(12)).toBeNull();

    await act(async () => {
      appStore.set(softCloseSessionAction, sid("S1"));
      appStore.set(finalizeSessionCloseAction, sid("S1"));
    });
    expect(appStore.get(gitInfoMapAtom)[sid("S1")]).toBeUndefined();

    expect(label(12)).toBeNull();
    expect(readsOf("S1")).toBe(1);
  });

  it("The cursor follows its pull request when the order changes", async () => {
    await mountList([12, 13], [["S0", "main"]]);
    await press("ArrowDown");

    await act(async () => appStore.set(prsCacheMapAtom, prCache([13, 12])));
    await press("KeyO");

    expect(requested()).toEqual([13]);
    await press("Enter");
    expect(appStore.get(activePrInChipMapAtom)[ws]).toBe(13);
  });
});
