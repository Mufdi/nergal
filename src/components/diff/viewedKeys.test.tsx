// @vitest-environment happy-dom
import { act, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PrViewer } from "@/components/git/PrViewer";
import { DiffView } from "@/components/plan/DiffView";
import { prDiffCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { activeSessionIdAtom } from "@/stores/workspace";
import { listState, markOf, viewedPrFilesMapAtom } from "@/stores/viewedFiles";
import { installMetrics } from "@/test/diffWorld";
import {
  changedText,
  edit,
  expectPressed,
  nextCheck,
  pressV,
  SESSION,
  sessionStore,
  settle,
  viewedBackend,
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
});
