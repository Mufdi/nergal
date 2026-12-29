// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import { open, press, resetWorld, rightPanel, writeButton } from "@/test/prGuideWorld";
import { act, cleanup } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { prDiffCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { callsOf } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

const wait = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));
const diffs = () => callsOf("get_pr_diff").map((call) => call.args.prNumber);

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  appStore.set(prDiffCacheMapAtom, {});
  resetWorld();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a pull request opened from the list", () => {
  it("G shows the guide while the file picker is open", async () => {
    await open({ row: false });
    await press("Enter");
    await wait(0);
    expect(rightPanel().textContent).toContain("PR files (2)");

    await press("KeyG");

    expect(rightPanel().textContent).not.toContain("PR files (2)");
    expect(writeButton()).toBeTruthy();
  });

  it("The diff of the row under the cursor is read before it opens", async () => {
    await open({ row: false });
    await wait(300);
    expect(diffs()).toEqual([12]);

    await press("Enter");
    await wait(0);

    expect(diffs()).toEqual([12]);
    expect(rightPanel().textContent).toContain("PR files (2)");
  });

  it("Rows that the cursor only passes are not read", async () => {
    await open({ row: false });
    await wait(50);
    await press("ArrowDown");
    await wait(300);

    expect(diffs()).toEqual([15]);
  });
});
