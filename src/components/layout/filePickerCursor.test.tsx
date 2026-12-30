// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: async () => null,
  listen: () => Promise.resolve(() => {}),
  subscribe: () => () => {},
  generateId: () => "id",
}));
vi.mock("@/components/panel/FileListView", async () => {
  const { useAtomValue } = await import("jotai");
  const { activeSessionFilesAtom } = await import("@/stores/files");
  return {
    FileListView: function FileListView() {
      return useAtomValue(activeSessionFilesAtom).map((f) => (
        <button key={f.path} data-nav-item onClick={() => opened.push(f.path)}>
          {f.path}
        </button>
      ));
    },
  };
});

import { NavigablePickerContainer } from "@/components/layout/RightPanel";
import { fileMapAtom } from "@/stores/files";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";

const opened: string[] = [];
const list = (...paths: string[]) =>
  act(async () =>
    appStore.set(fileMapAtom, { s1: paths.map((path) => ({ path, tool: "Edit", timestamp: 1 })) }),
  );
const picker = () => document.querySelector("[data-nav-container]")!;
const highlighted = () => document.querySelector("[data-nav-selected='true']")?.textContent;

beforeEach(async () => {
  opened.length = 0;
  appStore.set(activeSessionIdAtom, "s1");
  await list("a", "b", "c", "d");
  render(
    <Provider store={appStore}>
      <NavigablePickerContainer type="diff" />
    </Provider>,
  );
  await screen.findByText("a");
  await act(async () => new Promise((resolve) => setTimeout(resolve, 80)));
  for (let i = 0; i < 2; i += 1) fireEvent.keyDown(picker(), { key: "ArrowDown" });
  expect(highlighted()).toBe("c");
});
afterEach(() => vi.restoreAllMocks());

describe("The file picker while its list changes", () => {
  it("Enter opens the highlighted file after a row above it left", async () => {
    await list("b", "c", "d");
    fireEvent.keyDown(picker(), { key: "Enter" });
    expect(opened).toEqual(["c"]);
  });

  it("A neighbour takes the highlight of a row that left", async () => {
    await list("a", "b", "d");
    expect(highlighted()).toBe("d");
    fireEvent.keyDown(picker(), { key: "Enter" });
    expect(opened).toEqual(["d"]);
  });
});
