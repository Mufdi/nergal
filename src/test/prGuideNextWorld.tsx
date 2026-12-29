// The world goes first: loading a store before the app components leaves a shortcut without keys.
import { HEAD, click, fullView, press, resetWorld, ws } from "@/test/prGuideWorld";
import { act, screen } from "@testing-library/react";
import { expect } from "vitest";
import type { Config } from "@/lib/types";
import { configAtom } from "@/stores/config";
import { prsCacheMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { cancelLeaderPending } from "@/stores/leader";
import { translationMemoryAtom } from "@/stores/markdownTranslation";
import { next, resetNext } from "@/test/prGuideNextTauri";
import { backend } from "@/test/prGuideTauri";

export function resetNextWorld() {
  cancelLeaderPending();
  resetNext();
  appStore.set(translationMemoryAtom, new Map());
  resetWorld();
}

export function setAuto(on: boolean) {
  act(() => appStore.set(configAtom, { ...appStore.get(configAtom), pr_guide_auto: on } as Config));
}

export function describe12(body: string, cut = false) {
  next.descriptions[12] = { body, cut };
}

export async function openFullView() {
  await act(async () => {
    document.dispatchEvent(new CustomEvent("nergal:expand-zen-pr", { detail: { workspaceId: ws } }));
  });
  return fullView();
}

export async function closeFullView() {
  await click(fullView().firstElementChild as HTMLElement);
  expect(screen.queryByRole("dialog", { name: /full view/ })).toBeNull();
}

export async function focusFileList(view: HTMLElement) {
  const { fireEvent, within } = await import("@testing-library/react");
  await act(async () => void fireEvent.mouseDown(within(view).getByText(/^PR files \(/)));
}

/// The list poll reports that GitHub has a later update of the pull request.
export function listUpdated(updatedAt: string) {
  backend.prs = backend.prs.map((row) => ({ ...row, updated_at: updatedAt, head_ref_oid: HEAD }));
  act(() => appStore.set(prsCacheMapAtom, { [ws]: { data: backend.prs as never, fetchedAt: Date.now() } }));
}

export const isDisabled = (el: HTMLElement) =>
  el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true" || el.hasAttribute("data-disabled");

export const precedes = (first: Element, second: Element) =>
  (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

export async function leaderJ() {
  await press("Space", { ctrlKey: true });
  await press("KeyJ");
}

/// Answers every request, also those that a finished one lets start. An unknown passage gets `ES `.
export async function answerTranslations(known: Record<string, string> = {}) {
  await act(async () => {});
  while (next.translations.length > 0) {
    const request = next.translations.shift()!;
    await act(async () => request.resolve(request.passages.map((p) => known[p] ?? `ES ${p}`)));
  }
}

export const sentPassages = () => next.sent.flat();
