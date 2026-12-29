import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Provider } from "jotai";
import { vi } from "vitest";
import { PrViewer, type PrTabData } from "@/components/git/PrViewer";
import { prAnnotationsKey, prAnnotationsMapAtom, prDiffCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { deferredDiffs } from "@/test/diffRefreshWorld";

let run = 0;

function tabData(workspaceId: string, prNumber: number): PrTabData {
  return {
    workspaceId,
    prNumber,
    title: `Change ${prNumber}`,
    state: "OPEN",
    url: `https://example.invalid/pr/${prNumber}`,
    baseRefName: "main",
    headRefName: "topic",
    updatedAt: "2026-12-28T00:00:00Z",
  };
}

interface OpenPrOptions {
  diff?: string;
  /// Diffs of other pull requests, by number.
  others?: Record<number, string>;
  /// An expired cache entry: the viewer shows it at once and reads again in the background,
  /// and that read stays open until the test answers it.
  cached?: string;
  annotation?: { hunkIndex: number; text: string };
}

export async function openPr({ diff = "", others = {}, cached, annotation }: OpenPrOptions) {
  const ws = `w-pr-diff-${++run}`;
  const reads = deferredDiffs();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command !== "get_pr_diff") return null;
    const { prNumber } = args as { prNumber: number };
    if (prNumber !== 12) return others[prNumber];
    return cached === undefined ? diff : reads.read();
  });
  if (cached !== undefined) {
    appStore.set(prDiffCacheMapAtom, { [`${ws}:12`]: { text: cached, fetchedAt: 0 } });
  }
  if (annotation) {
    appStore.set(prAnnotationsMapAtom, {
      [prAnnotationsKey(ws, 12)]: [{ id: `a-${run}`, ...annotation }],
    });
  }

  const viewer = (prNumber: number) => (
    <Provider store={appStore}>
      <PrViewer data={tabData(ws, prNumber)} />
    </Provider>
  );
  const view = render(viewer(12));
  await act(async () => {});
  await shownFile(12, "a.ts");

  return {
    async refresh(next: string) {
      await reads.answer(0, next);
    },
    async showPr(prNumber: number) {
      view.rerender(viewer(prNumber));
      await act(async () => {});
    },
  };
}

export const shownFile = (prNumber: number, path: string) =>
  screen.findByRole("region", { name: `PR #${prNumber} diff for ${path}` });

export const chunkCounter = () =>
  screen.getByRole("button", { name: "Previous chunk (K)" }).previousElementSibling?.textContent;

export const note = (hunkIndex: number) =>
  document.querySelector<HTMLElement>(`[data-diff-item="note:${hunkIndex}"]`);

export const draftField = () =>
  screen.queryByPlaceholderText<HTMLTextAreaElement>(/What should change/);
