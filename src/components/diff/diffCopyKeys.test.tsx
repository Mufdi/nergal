// @vitest-environment happy-dom
import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffView } from "@/components/plan/DiffView";
import { worktreeRevisionMapAtom } from "@/stores/files";
import { activeSessionIdAtom } from "@/stores/workspace";
import {
  answerDiffs,
  chunkText,
  fileDiff,
  installMetrics,
  lineTexts,
  painted,
  PATH,
  press,
  renderInStore,
  SESSION,
  tenLineChunks,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => vi.restoreAllMocks());

const copies = () =>
  vi
    .mocked(invoke)
    .mock.calls.filter(([command]) => command === "terminal_clipboard_write")
    .map(([, args]) => (args as { text: string }).text);

const chunks = tenLineChunks(3);
const DIFF = fileDiff(PATH, ...chunks);
const header = [`diff --git a/${PATH} b/${PATH}`, `--- a/${PATH}`, `+++ b/${PATH}`];

async function show() {
  vi.mocked(invoke).mockClear();
  installMetrics();
  answerDiffs(DIFF);
  render(
    <Provider store={createStore()}>
      <DiffView filePath={PATH} sessionId={SESSION} />
      <div data-focus-zone="activity" tabIndex={-1} data-testid="drawer" />
      <div data-focus-zone="sidebar" tabIndex={-1} data-testid="sidebar" />
    </Provider>,
  );
  await painted();
}

describe("Copy keys of the diff", () => {
  it("C copies the active chunk as a patch, Shift+C the whole diff", async () => {
    await show();
    press("KeyJ");
    press("KeyC");
    expect(copies()).toEqual([`${[...header, ...chunkText(chunks[1])].join("\n")}\n`]);
    fireEvent.keyDown(document.body, { code: "KeyC", shiftKey: true });
    expect(copies()[1]).toBe(DIFF);
  });

  it("C does nothing with Ctrl, a held key, or the keys in the sidebar or the drawer", async () => {
    await show();
    press("KeyC", { ctrlKey: true });
    fireEvent.keyDown(document.body, { code: "KeyC", repeat: true });
    for (const place of ["drawer", "sidebar"]) fireEvent.keyDown(screen.getByTestId(place), { code: "KeyC" });
    expect(copies()).toEqual([]);
  });

  it("The drawer keeps its arrows", async () => {
    await show();
    fireEvent.keyDown(screen.getByTestId("drawer"), { code: "ArrowDown" });
    expect(screen.getByText("1/3")).toBeTruthy();
  });
});

describe("Changes made outside the edit tools", () => {
  it("A file that went back to its committed text shows no changes, not the whole file as new", async () => {
    vi.mocked(invoke).mockClear();
    installMetrics();
    let committed = false;
    vi.mocked(invoke).mockImplementation(async (command) =>
      command === "get_file_diff"
        ? { diff_text: fileDiff(PATH, { oldStart: 1, lines: [committed ? "+all" : "+one"] }), digest: "d", unchanged: committed }
        : null,
    );
    const store = createStore();
    renderInStore(<DiffView filePath={PATH} sessionId={SESSION} />, store);
    await painted();
    expect(lineTexts()).toEqual(["one"]);
    committed = true;
    await act(async () => store.set(worktreeRevisionMapAtom, { [SESSION]: 1 }));
    expect(lineTexts()).toEqual([]);
    expect(screen.getByText("No changes")).toBeTruthy();
    press("KeyC");
    expect(copies()).toEqual([]);
  });

  it("A finished shell command reads the open diff again", async () => {
    installMetrics();
    let text = "+one";
    answerDiffs(() => fileDiff(PATH, { oldStart: 1, lines: [text] }));
    const store = createStore();
    store.set(activeSessionIdAtom, SESSION);
    renderInStore(<DiffView filePath={PATH} sessionId={SESSION} />, store);
    await painted();
    text = "+two";
    await act(async () => store.set(worktreeRevisionMapAtom, { [SESSION]: 1 }));
    expect(lineTexts()).toEqual(["two"]);
  });
});
