import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { prInfoMapAtom, prSignalMapAtom, refreshPrInfoAction } from "@/stores/git";
import { workspacesAtom, type Workspace } from "@/stores/workspace";

const PR_12 = { number: 12, title: "t", state: "OPEN", url: "u12" };

function storeShowingPr12() {
  const store = createStore();
  const workspace: Workspace = {
    id: "w1",
    name: "w",
    repo_path: "/r",
    sessions: [
      {
        id: "s1",
        name: "s1",
        workspace_id: "w1",
        worktree_path: "/wt",
        worktree_branch: "feat-x",
        merge_target: "main",
        status: "idle",
        created_at: 0,
        updated_at: 0,
      },
    ],
    created_at: 0,
    is_git: true,
  };
  store.set(workspacesAtom, [workspace]);
  store.set(prSignalMapAtom, { s1: "none" });
  store.set(prInfoMapAtom, { s1: { data: PR_12, fetchedAt: 111, signal: "none" } });
  return store;
}

describe("PR pill and the answer of get_pr_status", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("A gh failure without a signature keeps the pill", async () => {
    const store = storeShowingPr12();
    invoke.mockRejectedValue("gh pr view failed: HTTP 401: Bad credentials");

    await store.set(refreshPrInfoAction, "s1");

    expect(store.get(prInfoMapAtom).s1.data).toEqual(PR_12);
  });

  it("A branch without a PR clears the pill", async () => {
    const store = storeShowingPr12();
    invoke.mockResolvedValue(null);

    await store.set(refreshPrInfoAction, "s1");

    expect(store.get(prInfoMapAtom).s1.data).toBeNull();
  });
});
