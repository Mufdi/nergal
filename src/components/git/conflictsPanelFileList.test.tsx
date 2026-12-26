// @vitest-environment happy-dom
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createStore, Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => ({ files: [] as string[] }));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === "get_conflicted_files") return backend.files;
    if (command === "has_pending_merge") return false;
    if (command === "get_file_conflict_versions") return { ours: "a\n", theirs: "b\n", merged: "c\n" };
    return undefined;
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { ConflictsPanel } from "@/components/git/ConflictsPanel";
import { conflictedFilesMapAtom } from "@/stores/git";
import { activeSessionIdAtom } from "@/stores/workspace";

const EMPTY_STATE = "No conflicts — nothing to resolve here.";

async function mountPanel(files: string[]) {
  backend.files = files;
  const store = createStore();
  store.set(activeSessionIdAtom, "s1");
  store.set(conflictedFilesMapAtom, { s1: files });
  await act(async () => {
    render(
      <Provider store={store}>
        <ConflictsPanel sessionId="s1" />
      </Provider>,
    );
  });
  return async (next: string[]) => {
    backend.files = next;
    await act(async () => store.set(conflictedFilesMapAtom, { s1: next }));
  };
}

describe("ConflictsPanel when the conflicted file list changes", () => {
  it("shows the empty state once the last conflicted file is gone", async () => {
    const changeFiles = await mountPanel(["a.txt", "b.txt"]);
    expect(screen.getByText("1/2")).toBeTruthy();

    await changeFiles([]);

    expect(screen.getByText(EMPTY_STATE)).toBeTruthy();
  });

  it("lists the files and navigates between them when conflicts appear", async () => {
    const changeFiles = await mountPanel([]);
    expect(screen.getByText(EMPTY_STATE)).toBeTruthy();

    await changeFiles(["a.txt", "b.txt"]);
    expect(screen.getByText("1/2")).toBeTruthy();

    await userEvent.setup().click(screen.getByRole("button", { name: "Next file" }));

    expect(screen.getByText("2/2")).toBeTruthy();
  });
});
