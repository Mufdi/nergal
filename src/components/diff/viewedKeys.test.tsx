// @vitest-environment happy-dom
import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PrViewer } from "@/components/git/PrViewer";
import { FilesChip } from "@/components/git/chips/FilesChip";
import { DiffView } from "@/components/plan/DiffView";
import { prDiffCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { activeSessionIdAtom } from "@/stores/workspace";
import { listState, markOf, viewedPrFilesMapAtom } from "@/stores/viewedFiles";
import { focusZoneAtom } from "@/stores/shortcuts";
import { installMetrics, separators } from "@/test/diffWorld";
import {
  changedText,
  edit,
  expectPressed,
  filesRow,
  nextCheck,
  pressV,
  SESSION,
  sessionStore,
  settle,
  viewedBackend,
  viewedButton,
} from "@/test/viewedWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  installMetrics();
});

afterEach(() => {
  act(() => appStore.set(leaderPendingAtom, null));
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const A = "src/a.ts";
const ONE = edit(A, "const x = 1;");

async function showDiff() {
  render(
    <Provider store={sessionStore()}>
      <DiffView filePath={A} sessionId={SESSION} />
      <div data-focus-zone="linear">
        <button type="button">Issue</button>
      </div>
    </Provider>,
  );
  await settle();
}

describe("V and the reads of the viewed files", () => {
  it("leaves V to the Linear panel and to a pending leader chord", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    await showDiff();

    await pressV({}, screen.getByRole("button", { name: "Issue" }));
    act(() => appStore.set(leaderPendingAtom, { mode: "awaiting", hintNonContinuation: false }));
    await pressV();

    expect(backend.calls("set_file_viewed")).toEqual([]);
  });

  it("reads once for each check while the digests never match", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.mark(A);
    const respond = vi.mocked((await import("@tauri-apps/api/core")).invoke);
    const real = respond.getMockImplementation()!;
    respond.mockImplementation(async (command, args) => {
      const answer = await real(command, args);
      if (command !== "get_viewed_files") return answer;
      return (answer as object[]).map((file) => ({ ...file, current: "never" }));
    });
    await showDiff();
    const reads = backend.calls("get_file_diff").length;
    expect(reads).toBeLessThanOrEqual(2);

    await nextCheck();

    expect(backend.calls("get_file_diff")).toHaveLength(reads + 1);
  });

  it("a push that lands during a save reaches the lists", async () => {
    const ws = "w-viewed-keys";
    const before = edit("b.ts", "const b = 1;");
    const pushed = edit("b.ts", "const b = 2;");
    const backend = viewedBackend();
    appStore.set(activeSessionIdAtom, SESSION);
    appStore.set(prDiffCacheMapAtom, { [`${ws}:12`]: { text: before, fetchedAt: 0 } });
    backend.prDiffs.set(12, pushed);
    backend.holding.add("get_pr_diff");
    render(
      <Provider store={appStore}>
        <PrViewer
          data={{
            workspaceId: ws,
            prNumber: 12,
            title: "Change",
            state: "OPEN",
            url: "https://example.invalid/pr/12",
            baseRefName: "main",
            headRefName: "topic",
            updatedAt: "2026-12-28T00:00:00Z",
          }}
        />
      </Provider>,
    );
    await settle();
    backend.holding.add("set_pr_file_viewed");
    await pressV();
    expectPressed(true);
    const [diff, save] = backend.held;

    await diff.release();
    await settle();
    expectPressed(false);
    expect(changedText()).not.toBeNull();
    await save.release();
    await settle();

    expect(listState(markOf(appStore.get(viewedPrFilesMapAtom)[`${ws}:12`], "b.ts"))).toBe("changed");
    expect(changedText()).not.toBeNull();
  });

  it("a button of the diff header that has the keyboard focus keeps its Space", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    await showDiff();

    for (const name of ["Viewed", "Copy diff"]) {
      const button = screen.getByRole("button", { name });
      act(() => button.focus());
      expect(fireEvent.keyDown(button, { code: "Space" }), `${name} keeps Space`).toBe(true);
    }
    expect(separators()[0].textContent).not.toContain("hidden");

    expect(fireEvent.keyDown(document.body, { code: "Space" })).toBe(false);
    expect(separators()[0].textContent).toContain("hidden");
  });

  it("the Files list leaves Space and Enter to a focused button of its open diff", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.changes({ unstaged: [A] });
    const store = sessionStore();
    store.set(focusZoneAtom, "panel");
    render(
      <Provider store={store}>
        <FilesChip sessionId={SESSION} ahead={0} />
      </Provider>,
    );
    await settle();
    fireEvent.click(filesRow("a.ts").querySelector("button")!);
    await settle();
    const button = viewedButton()!;
    act(() => button.focus());

    for (const code of ["Space", "Enter"]) {
      expect(fireEvent.keyDown(button, { code }), `the button keeps ${code}`).toBe(true);
    }
    expect(backend.calls("git_stage_file")).toEqual([]);
  });

  it("the Files list checks its marks once for each refresh of its status", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    backend.changes({ unstaged: [A] });
    const store = sessionStore();
    render(
      <Provider store={store}>
        <FilesChip sessionId={SESSION} ahead={0} />
      </Provider>,
    );
    await settle();
    const count = () => backend.calls("get_viewed_files").length;
    expect(count()).toBe(1);

    await nextCheck();
    await nextCheck();
    expect(count()).toBe(3);

    await backend.agentEdit(store, A, ONE);
    expect(count()).toBe(4);
  });

  it("Space after a click on Viewed folds the chunk", async () => {
    const backend = viewedBackend();
    backend.write(A, ONE);
    await showDiff();
    const button = viewedButton()!;
    // WebKitGTK answers this for a button that the mouse left focused.
    const matches = button.matches.bind(button);
    Object.defineProperty(button, "matches", {
      value: (selector: string) => selector === "button:focus-visible" || matches(selector),
    });

    fireEvent.mouseDown(button);
    button.focus();
    await act(async () => void fireEvent.click(button));
    await settle();
    fireEvent.keyDown(button, { code: "Space", key: " " });

    expect(separators()[0].textContent).toContain("hidden");
    expect(backend.calls("set_file_viewed")).toHaveLength(1);
  });

  it("the diff of a commit takes no mark, even when its answer has a digest", async () => {
    const backend = viewedBackend();
    const answer = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command, args, options) => {
      if (command === "get_commit_file_diff") return { diff_text: ONE, digest: "d1", unchanged: false };
      return answer(command, args, options);
    });
    render(
      <Provider store={sessionStore()}>
        <DiffView
          filePath={A}
          sessionId={SESSION}
          commit={{ hash: "abc", scope: { kind: "session", sessionId: SESSION } }}
        />
      </Provider>,
    );
    await settle();
    expect(separators().length).toBeGreaterThan(0);

    expect(viewedButton()).toBeNull();
    await pressV();
    expect(backend.calls("set_file_viewed")).toEqual([]);
  });

  it("a renamed file of the Files list names its old path", async () => {
    viewedBackend();
    const answer = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command, args, options) => {
      if (command === "get_git_status")
        return {
          staged: [{ path: "src/new.ts", status: "Rename", old_path: "src/old.ts" }],
          unstaged: [],
          untracked: [],
        };
      return answer(command, args, options);
    });
    render(
      <Provider store={sessionStore()}>
        <FilesChip sessionId={SESSION} ahead={0} />
      </Provider>,
    );
    await settle();

    const name = within(filesRow("new.ts")).getByText("new.ts");
    await act(async () => void fireEvent.focus(name));
    await act(async () => void fireEvent.pointerEnter(name, { pointerType: "mouse" }));
    await act(async () => void fireEvent.mouseMove(name));
    await settle();
    const tip = document.querySelector("[data-slot='tooltip-content']");
    expect(tip?.textContent).toBe("src/old.ts → src/new.ts");
  });
});
