import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const { listeners } = vi.hoisted(() => ({
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: (event: { payload: unknown }) => void) => {
    listeners.set(name, handler);
    return () => {};
  }),
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { setupWorktreeIncludeListener } from "./worktreeInclude";

const OVER_LIMIT = "over the limit of 1,000 files or 256 MiB";

async function receive(payload: unknown) {
  await setupWorktreeIncludeListener(createStore());
  listeners.get("worktree:include-skipped")?.({ payload });
}

beforeEach(() => {
  listeners.clear();
  resetFakeToast();
});

describe("worktree include notice", () => {
  it("The notice names what was left out", async () => {
    await receive({
      worktree: "docs-1",
      skipped: [
        { path: "CLAUDE.md", reason: "symbolic link" },
        { path: "node_modules/", reason: OVER_LIMIT },
      ],
      total: 2,
    });

    expect(fakeToast.raised).toEqual([
      expect.objectContaining({
        id: "worktree-include:docs-1",
        type: "info",
        message: "2 items not copied to docs-1",
        description: `CLAUDE.md (symbolic link), node_modules/ (${OVER_LIMIT})`,
      }),
    ]);
  });

  it("A long notice is shortened", async () => {
    await receive({
      worktree: "docs-1",
      skipped: [1, 2, 3, 4, 5].map((i) => ({ path: `l${i}`, reason: "symbolic link" })),
      total: 7,
    });

    expect(fakeToast.raised).toHaveLength(1);
    const [toast] = fakeToast.raised;
    expect(toast.message).toBe("7 items not copied to docs-1");
    for (const i of [1, 2, 3, 4, 5]) expect(toast.description).toContain(`l${i} (symbolic link)`);
    expect(toast.description).toMatch(/and 2 more$/);
  });

  it("A linked list is not read", async () => {
    await receive({
      worktree: "docs-1",
      skipped: [],
      total: 0,
      problem: ".worktreeinclude is a symbolic link",
    });

    expect(fakeToast.raised).toEqual([
      expect.objectContaining({
        id: "worktree-include:docs-1",
        type: "info",
        message: "Files not copied to docs-1",
        description: ".worktreeinclude is a symbolic link",
      }),
    ]);
  });
});
