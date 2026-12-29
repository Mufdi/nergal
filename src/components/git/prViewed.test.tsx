// @vitest-environment happy-dom
import { act, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PrViewer, type PrTabData } from "@/components/git/PrViewer";
import { ZenMode } from "@/components/zen/ZenMode";
import { prDiffCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";
import { closeZenModeAtom, prZenAtom } from "@/stores/zenMode";
import { installMetrics, lineTexts, press } from "@/test/diffWorld";
import {
  edit,
  expectPressed,
  markIn,
  pressV,
  SESSION,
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

let run = 0;
let ws = "";

beforeEach(() => {
  ws = `w-viewed-${++run}`;
  installMetrics();
  appStore.set(activeSessionIdAtom, SESSION);
});

afterEach(() => {
  act(() => appStore.set(closeZenModeAtom));
  vi.restoreAllMocks();
});

const A = edit("a.ts", "const a = 1;");
const B = edit("b.ts", "const b = 1;");
const B_PUSHED = edit("b.ts", "const b = 2;");

function tabData(prNumber: number): PrTabData {
  return {
    workspaceId: ws,
    prNumber,
    title: `Change ${prNumber}`,
    state: "OPEN",
    url: `https://example.invalid/pr/${prNumber}`,
    baseRefName: "main",
    headRefName: "topic",
    updatedAt: "2026-12-28T00:00:00Z",
  };
}

const viewer = (prNumber: number) => (
  <Provider store={appStore}>
    <PrViewer data={tabData(prNumber)} />
  </Provider>
);

async function openPr(prNumber = 12) {
  const view = render(viewer(prNumber));
  await settle();
  return view;
}

async function togglePicker() {
  act(() => {
    document.dispatchEvent(new CustomEvent("nergal:toggle-file-picker"));
  });
  await settle();
}

function pickerRow(path: string): HTMLElement {
  const row = screen
    .getAllByRole("button")
    .find((button) => button.textContent!.startsWith(path) && button.textContent!.includes("+"));
  expect(row, `picker row of ${path}`).toBeDefined();
  return row!;
}

async function nextFile() {
  press("ArrowRight", { ctrlKey: true });
  await settle();
}

async function bothViewed() {
  const backend = viewedBackend();
  backend.prDiffs.set(12, A + B);
  const view = await openPr();
  await pressV();
  await nextFile();
  await pressV();
  return { backend, view };
}

describe("A file of a pull request can be marked as viewed", () => {
  it("A push changes one of two viewed files", async () => {
    const { backend, view } = await bothViewed();
    const saved = backend.calls("set_pr_file_viewed");
    expect(saved.map(({ workspaceId, prNumber, path }) => ({ workspaceId, prNumber, path }))).toEqual([
      { workspaceId: ws, prNumber: 12, path: "a.ts" },
      { workspaceId: ws, prNumber: 12, path: "b.ts" },
    ]);
    expect(saved[0].diffText).toContain("+const a = 1;");
    expect(saved[0].diffText).not.toContain("b.ts");
    const listed = backend.calls("get_viewed_pr_files").slice(-1)[0];
    expect(listed.files).toEqual([
      { path: "a.ts", diff_text: saved[0].diffText },
      { path: "b.ts", diff_text: saved[1].diffText },
    ]);
    view.unmount();

    backend.prDiffs.set(12, A + B_PUSHED);
    const cache = appStore.get(prDiffCacheMapAtom);
    appStore.set(prDiffCacheMapAtom, {
      ...cache,
      [`${ws}:12`]: { ...cache[`${ws}:12`], fetchedAt: 0 },
    });
    await openPr();
    await togglePicker();

    expect(markIn(pickerRow("a.ts"))).toBe("Viewed");
    expect(markIn(pickerRow("b.ts"))).toBe("Changed since viewed");
  });

  it("A push under the open diff unpresses the button of the changed file", async () => {
    const backend = viewedBackend();
    appStore.set(prDiffCacheMapAtom, { [`${ws}:12`]: { text: B, fetchedAt: 0 } });
    backend.prDiffs.set(12, B_PUSHED);
    backend.holding.add("get_pr_diff");
    await openPr();
    await pressV();
    expectPressed(true);

    await backend.held[0].release();
    await settle();

    expect(lineTexts()).toContain("const b = 2;");
    expectPressed(false);
    expect(screen.queryByText("Changed since viewed")).not.toBeNull();
  });

  it("The file list of the full view shows the states of a pull request", async () => {
    const backend = viewedBackend();
    backend.prDiffs.set(12, A + B);
    appStore.set(prZenAtom, tabData(12));
    render(
      <Provider store={appStore}>
        <ZenMode />
      </Provider>,
    );
    await settle();
    expect(markIn(pickerRow("a.ts"))).toBeNull();

    await pressV();

    expect(markIn(pickerRow("a.ts"))).toBe("Viewed");
    expect(markIn(pickerRow("b.ts"))).toBeNull();
  });

  it("Marks belong to one pull request", async () => {
    const backend = viewedBackend();
    backend.prDiffs.set(12, A);
    backend.prDiffs.set(15, A);
    const view = await openPr();
    await pressV();
    expectPressed(true);

    view.rerender(viewer(15));
    await settle();

    expectPressed(false);
    expect(backend.calls("get_viewed_pr_files").slice(-1)[0]).toMatchObject({
      workspaceId: ws,
      prNumber: 15,
    });
    await togglePicker();
    expect(markIn(pickerRow("a.ts"))).toBeNull();
  });

  it("V waits for the file picker to close", async () => {
    const backend = viewedBackend();
    backend.prDiffs.set(12, A + B);
    await openPr();
    expectPressed(false);
    await togglePicker();

    await pressV();
    expect(backend.calls("set_pr_file_viewed")).toEqual([]);

    await togglePicker();
    await pressV();
    expect(backend.calls("set_pr_file_viewed")).toHaveLength(1);
  });

  it("V marks no file in the Guide view", async () => {
    const backend = viewedBackend();
    backend.prDiffs.set(12, A);
    await openPr();
    expect(screen.queryByText("viewed")).not.toBeNull();

    press("KeyG");
    await settle();
    await pressV();

    expect(backend.calls("set_pr_file_viewed")).toEqual([]);
    expect(screen.queryByText("viewed")).toBeNull();
    expect(viewedButton()).toBeNull();
  });
});
