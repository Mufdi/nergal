// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FilesChip } from "@/components/git/chips/FilesChip";
import { DiffView } from "@/components/plan/DiffView";
import { ZenMode } from "@/components/zen/ZenMode";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { installMetrics, lineTexts, newFileDiff } from "@/test/diffWorld";
import {
  binaryDiff,
  changedText,
  deletedDiff,
  edit,
  emptyNewDiff,
  expectPressed,
  filesRow,
  markIn,
  nextCheck,
  pressV,
  ROOT,
  SESSION,
  sessionStore,
  settle,
  viewedBackend,
  viewedButton,
  zenRow,
  zenTitle,
} from "@/test/viewedWorld";
import { openZenModeAtom } from "@/stores/zenMode";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  resetFakeToast();
  installMetrics();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const A = "src/a.ts";
const ONE = edit(A, "const x = 1;");
const TWO = edit(A, "const x = 2;");

type Store = ReturnType<typeof sessionStore>;

async function show(ui: ReactNode, store: Store = sessionStore()) {
  const view = render(<Provider store={store}>{ui}</Provider>);
  await settle();
  return { store, ...view };
}

const panel = (filePath = A) => <DiffView filePath={filePath} sessionId={SESSION} />;

async function openFull(store: Store, filePath: string, files: string[], commit?: string) {
  act(() => {
    store.set(openZenModeAtom, {
      filePath,
      sessionId: SESSION,
      files,
      commit: commit ? { hash: commit, scope: { kind: "session", sessionId: SESSION } } : undefined,
    });
  });
  await settle();
}

describe("A file of the session diff can be marked as viewed", () => {
  it("V marks and unmarks the file", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    await show(
      <>
        {panel()}
        <textarea aria-label="Commit message" />
      </>,
    );
    expect(lineTexts()).toContain("const x = 1;");
    expectPressed(false);

    await pressV();
    expectPressed(true);
    expect(backend.calls("set_file_viewed")).toEqual([
      { sessionId: SESSION, filePath: A, diffText: ONE },
    ]);

    await pressV({ repeat: true });
    await pressV({ ctrlKey: true });
    await pressV({}, screen.getByRole("textbox", { name: "Commit message" }));
    expectPressed(true);
    expect(backend.calls("set_file_viewed")).toHaveLength(1);

    await pressV();
    expectPressed(false);
    expect(backend.calls("set_file_viewed")[1].diffText ?? null).toBeNull();
    expect(backend.marks.size).toBe(0);
  });

  it("Only the view with the keys takes the mark", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.write("src/b.ts", edit("src/b.ts", "const b = 1;"));
    const store = sessionStore();
    await openFull(store, "src/b.ts", [A, "src/b.ts"]);
    await show(
      <>
        {panel()}
        <ZenMode />
      </>,
      store,
    );

    await pressV();

    expect(backend.calls("set_file_viewed").map((args) => args.filePath)).toEqual(["src/b.ts"]);
    expectPressed(true, screen.getByRole("dialog"));
    expect(backend.marks.size).toBe(1);
  });

  it("A commit has no mark", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.mark(A);
    const store = sessionStore();
    await openFull(store, A, [A]);
    await show(<ZenMode />, store);
    expectPressed(true);
    expect(zenTitle(1).textContent).toContain("1 viewed");

    await openFull(store, A, [A], "1a2b3c4");
    expect(lineTexts()).toContain("const x = 1;");
    await pressV();

    expect(viewedButton()).toBeNull();
    expect(changedText()).toBeNull();
    expect(backend.calls("set_file_viewed")).toEqual([]);
    expect(markIn(zenRow(1, "a.ts"))).toBeNull();
    expect(zenTitle(1).textContent).not.toContain("viewed");
  });

  it("A file without lines can be viewed", async () => {
    const backend = viewedBackend();
    backend.write("logo.png", binaryDiff("logo.png"));
    backend.write("empty.txt", emptyNewDiff("empty.txt"));

    for (const path of ["logo.png", "empty.txt"]) {
      const view = await show(panel(path));
      expectPressed(false);
      await pressV();
      expectPressed(true);
      view.unmount();
    }

    expect(backend.calls("set_file_viewed").map((args) => args.filePath)).toEqual([
      "logo.png",
      "empty.txt",
    ]);
    expect(backend.marks.size).toBe(2);
  });

  it("A failed save returns the button", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    await show(panel());
    expectPressed(false);
    backend.failing.add("set_file_viewed");

    await pressV();

    expect(backend.calls("set_file_viewed")).toHaveLength(1);
    expectPressed(false);
    expect(fakeToast.raised.map((toast) => toast.message)).toEqual([
      "Could not save the viewed mark",
    ]);
  });

  it("A viewed new file that is committed with its diff open is read once and has no button", async () => {
    const backend = viewedBackend();
    backend.write("src/new.ts", newFileDiff("src/new.ts", ["const fresh = 1;"]));
    await show(panel("src/new.ts"));
    await pressV();
    expectPressed(true);
    const reads = backend.calls("get_file_diff").length;

    backend.commit("src/new.ts");
    await nextCheck();

    expect(viewedButton()).toBeNull();
    expect(changedText()).toBeNull();
    expect(backend.calls("get_file_diff")).toHaveLength(reads + 1);

    await nextCheck();
    await nextCheck();
    await pressV();
    expect(backend.calls("get_file_diff")).toHaveLength(reads + 1);
    expect(backend.calls("set_file_viewed")).toHaveLength(1);
  });
});

describe("A viewed file that changes says so", () => {
  it("The agent edits a viewed file", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    const { store } = await show(panel());
    await pressV();
    expectPressed(true);

    await backend.agentEdit(store, A, TWO);

    expect(lineTexts()).toContain("const x = 2;");
    expect(changedText()).not.toBeNull();
    expectPressed(false);

    await pressV();
    expectPressed(true);
    expect(changedText()).toBeNull();
    expect(backend.calls("set_file_viewed").slice(-1)[0]?.diffText).toBe(TWO);
  });

  it("A reverted edit is viewed again", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    const { store } = await show(panel());
    await pressV();
    await backend.agentEdit(store, A, TWO);
    expect(changedText()).not.toBeNull();

    await backend.agentEdit(store, A, ONE);

    expectPressed(true);
    expect(changedText()).toBeNull();
    expect(backend.calls("set_file_viewed")).toHaveLength(1);
  });

  it("One press clears a change made outside the agent", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.mark(A);
    backend.changes({ unstaged: [A] });
    await show(<FilesChip sessionId={SESSION} ahead={0} />);
    fireEvent.click(filesRow("a.ts").querySelector("button")!);
    await settle();
    expectPressed(true);

    backend.write(A, TWO);
    await nextCheck();

    expect(changedText()).not.toBeNull();
    expect(lineTexts()).toContain("const x = 2;");
    await pressV();
    await nextCheck();
    expectPressed(true);
    expect(changedText()).toBeNull();
    expect(markIn(filesRow("a.ts"))).toBe("Viewed");
  });

  it("An edit during the press shows as changed", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.changes({ unstaged: [A] });
    await show(
      <>
        <FilesChip sessionId={SESSION} ahead={0} />
        {panel()}
      </>,
    );
    expect(lineTexts()).toContain("const x = 1;");

    backend.write(A, TWO);
    await pressV();
    await nextCheck();

    expect(backend.calls("set_file_viewed")[0].diffText).toBe(ONE);
    expect(markIn(filesRow("a.ts"))).toBe("Changed since viewed");
    expect(lineTexts()).toContain("const x = 2;");
    await pressV();
    await nextCheck();
    expectPressed(true);
    expect(markIn(filesRow("a.ts"))).toBe("Viewed");
  });

  it("The first check reads the diff again when the file has another digest", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.mark(A);
    backend.holding.add("get_viewed_files");
    await show(panel());
    expect(lineTexts()).toContain("const x = 1;");
    expect(backend.held, "a check in flight").toHaveLength(1);

    backend.holding.clear();
    backend.write(A, TWO);
    await backend.held[0].release();
    await nextCheck();

    expect(lineTexts()).toContain("const x = 2;");
    expect(changedText()).not.toBeNull();
  });

  it("A commit is not a change", async () => {
    const backend = viewedBackend();
    const old = deletedDiff("old.ts", ["gone"]);
    backend.write(A, ONE);
    backend.write("old.ts", old);
    backend.mark(A);
    const store = sessionStore();
    await openFull(store, A, [A, "old.ts"]);
    await show(<ZenMode />, store);
    expectPressed(true);
    expect(markIn(zenRow(2, "a.ts"))).toBe("Viewed");

    backend.commit(A);
    await nextCheck();
    expect(viewedButton()).toBeNull();
    expect(changedText()).toBeNull();
    expect(markIn(zenRow(2, "a.ts"))).toBeNull();

    await backend.agentEdit(store, A, TWO);
    await nextCheck();
    expect(changedText()).not.toBeNull();
    expect(markIn(zenRow(2, "a.ts"))).toBe("Changed since viewed");

    fireEvent.click(zenRow(2, "old.ts"));
    await settle();
    await pressV();
    expect(markIn(zenRow(2, "old.ts"))).toBe("Viewed");

    backend.commit("old.ts");
    await nextCheck();
    expect(markIn(zenRow(2, "old.ts"))).toBeNull();
    expect(viewedButton()).toBeNull();
  });
});

describe("The file lists show the marks", () => {
  it("A press shows in the other views at once", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.changes({ unstaged: [A] });
    await show(
      <>
        <FilesChip sessionId={SESSION} ahead={0} />
        {panel(`${ROOT}${A}`)}
      </>,
    );
    expect(markIn(filesRow("a.ts"))).toBeNull();
    const statusReads = backend.calls("get_git_status").length;

    await pressV();

    expect(markIn(filesRow("a.ts"))).toBe("Viewed");
    expect(backend.calls("get_git_status")).toHaveLength(statusReads);
  });
});
