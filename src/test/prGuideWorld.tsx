import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider, useAtomValue } from "jotai";
import { expect, vi } from "vitest";
import { PrsChip } from "@/components/git/chips/PrsChip";
import { ZenMode } from "@/components/zen/ZenMode";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { getActiveConfirm, resolveConfirm } from "@/lib/confirm";
import { configAtom, configLoadedAtom, settingsOpenAtom, settingsSectionRequestAtom } from "@/stores/config";
import {
  activePrInChipMapAtom,
  gitChipModeAtom,
  gitInfoMapAtom,
  prAnnotationsMapAtom,
  prsCacheMapAtom,
} from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import { closeZenModeAtom } from "@/stores/zenMode";
import { backend, callsOf, type GuideResult, type GuideSection } from "@/test/prGuideTauri";

export const HEAD = "aaa111";
const BRANCH = "nergal/guide";

export let ws = "";
let run = 0;

export const sessionId = () => `s-${run}`;

interface Chunk {
  at?: number;
  lines: string[];
}

export function chunk(name: string, at = 1): Chunk {
  return { at, lines: [`-${name}-old`, `+${name}-new`] };
}

export function file(path: string, ...chunks: Chunk[]): string[] {
  const quoted = path.startsWith('"');
  const [a, b] = quoted ? [`"a/${path.slice(1)}`, `"b/${path.slice(1)}`] : [`a/${path}`, `b/${path}`];
  return [
    `diff --git ${a} ${b}`,
    `--- ${a}`,
    `+++ ${b}`,
    ...chunks.flatMap(({ at = 1, lines }) => {
      const old = lines.filter((line) => !line.startsWith("+")).length;
      const next = lines.filter((line) => !line.startsWith("-")).length;
      return [`@@ -${at},${old} +${at},${next} @@`, ...lines];
    }),
  ];
}

export const diff = (...files: string[][]) => `${files.flat().join("\n")}\n`;

/// Chunks 1 and 2 are in a.ts, chunk 3 is in b.ts.
export const DIFF = diff(file("a.ts", chunk("one"), chunk("two", 20)), file("b.ts", chunk("three")));

export const CORE: GuideSection = { title: "Core", explanation: "Why the core changes.", chunks: [3] };
export const SUPPORT: GuideSection = { title: "Support", explanation: "Why the support changes.", chunks: [1, 2] };

export const section = (title: string, chunks: number[], explanation = `About ${title}.`): GuideSection => ({
  title,
  explanation,
  chunks,
});

export function answer(sections: GuideSection[] = [CORE, SUPPORT], patch: Partial<GuideResult> = {}): GuideResult {
  return { head: HEAD, diff: DIFF, sections, partly_read: [], not_read: [], ...patch };
}

function pr(number: number, head: string) {
  return {
    number,
    title: `Guide ${number}`,
    state: "OPEN",
    url: `https://example.invalid/pr/${number}`,
    base_ref_name: "main",
    head_ref_name: BRANCH,
    head_ref_oid: head,
    updated_at: "2026-12-26T00:00:00Z",
  };
}

/// What the list poll of the git panel stores when a read arrives.
export function listRead(head: string, fetchedAt = Date.now()) {
  backend.prs = [pr(12, head), pr(15, head)];
  act(() => appStore.set(prsCacheMapAtom, { [ws]: { data: backend.prs as never, fetchedAt } }));
}

export function resetWorld() {
  run += 1;
  ws = `w-${run}`;
  backend.calls.length = 0;
  backend.runs.length = 0;
  backend.diffs = { 12: DIFF, 15: diff(file("z.ts", chunk("fifteen"))) };
  backend.branches = { [sessionId()]: BRANCH };
  appStore.set(closeZenModeAtom);
  appStore.set(settingsOpenAtom, false);
  appStore.set(configAtom, { ...appStore.get(configAtom), pr_guide_auto: false });
  appStore.set(configLoadedAtom, true);
  appStore.set(settingsSectionRequestAtom, null);
  if (getActiveConfirm()) resolveConfirm(false);
  appStore.set(workspacesAtom, [
    {
      id: ws,
      name: "proj",
      repo_path: "/work/proj",
      created_at: 0,
      is_git: true,
      sessions: [
        {
          id: sessionId(),
          name: "S0",
          workspace_id: ws,
          worktree_path: "/work/s0",
          worktree_branch: null,
          merge_target: null,
          status: "idle",
          created_at: 0,
          updated_at: 0,
        },
      ],
    },
  ]);
  appStore.set(activeSessionIdAtom, sessionId());
  appStore.set(gitInfoMapAtom, {
    [sessionId()]: { branch: BRANCH, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 },
  });
  appStore.set(gitChipModeAtom, { [sessionId()]: "prs" });
  appStore.set(prAnnotationsMapAtom, {});
  appStore.set(focusZoneAtom, "panel");
  listRead(HEAD);
}

function Keys() {
  useKeyboardShortcuts();
  return null;
}

function RightSide() {
  const id = useAtomValue(activeSessionIdAtom);
  if (!id) return null;
  return (
    <div data-testid="right-panel" data-focus-zone="panel">
      <PrsChip sessionId={id} workspaceId={ws} />
    </div>
  );
}

export const rightPanel = () => screen.getByTestId("right-panel");
export const fullView = () => screen.getByRole("dialog", { name: /full view/ });

export async function open({ row = true } = {}) {
  appStore.set(activePrInChipMapAtom, { [ws]: row ? 12 : null });
  render(
    <Provider store={appStore}>
      <Keys />
      <RightSide />
      <ZenMode />
      <textarea aria-label="outside" />
    </Provider>,
  );
  await act(async () => {});
  return userEvent.setup();
}

type Mods = { ctrlKey?: boolean; shiftKey?: boolean; repeat?: boolean };

export async function press(code: string, mods: Mods = {}) {
  const key = code.startsWith("Key") ? code.slice(3).toLowerCase() : code === "Space" ? " " : code;
  await act(async () => {
    fireEvent.keyDown(document.activeElement ?? document.body, { code, key, ...mods });
  });
}

export async function click(element: HTMLElement) {
  await act(async () => {
    fireEvent.click(element);
  });
}

export const button = (name: string | RegExp, scope: HTMLElement = rightPanel()) =>
  within(scope).getByRole("button", { name });

export const writeButton = () => button(/^Write guide/);
export const generated = () => callsOf("generate_pr_guide");

export async function finish(result: GuideResult = answer()) {
  const pending = backend.runs[backend.runs.length - 1];
  await act(async () => pending.resolve(result));
}

export async function fail(code: string, message?: string) {
  const pending = backend.runs[backend.runs.length - 1];
  await act(async () => pending.reject({ code, message }));
}

/// From the Diff view of a pull request without a guide to a shown guide.
export async function writeGuide(result: GuideResult = answer()) {
  await press("KeyG");
  await click(writeButton());
  await finish(result);
}

export const guideChunk = (n: number, scope: HTMLElement = rightPanel()) =>
  within(scope).queryByRole("group", { name: `Chunk ${n}` });

export function shownChunks(scope: HTMLElement = rightPanel()): number[] {
  return within(scope)
    .queryAllByRole("group", { name: /^Chunk \d+$/ })
    .map((el) => Number(el.getAttribute("aria-label")?.slice("Chunk ".length)));
}

export function activeChunk(scope: HTMLElement = rightPanel()): number | null {
  const current = within(scope)
    .queryAllByRole("group", { name: /^Chunk \d+$/ })
    .filter((el) => el.getAttribute("aria-current") === "true");
  expect(current.length, "at most one active chunk").toBeLessThanOrEqual(1);
  return current.length ? Number(current[0].getAttribute("aria-label")?.slice("Chunk ".length)) : null;
}

export const sectionOf = (title: string, scope: HTMLElement = rightPanel()) =>
  within(scope).getByRole("region", { name: title });

export function sectionTitles(scope: HTMLElement = rightPanel()): string[] {
  return within(scope)
    .queryAllByRole("region")
    .map((el) => el.getAttribute("aria-label") ?? "")
    .filter((name) => !/^PR #\d+ diff for/.test(name));
}

export function titleButton(title: string) {
  const escaped = title.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return within(sectionOf(title)).getByRole("button", { name: new RegExp(`^${escaped}`) });
}

/// The file and the chunk position that the Diff view shows, such as "a.ts 2/2". Null outside it.
export function diffAt(scope: HTMLElement = rightPanel()): string | null {
  const region = within(scope).queryByRole("region", { name: /^PR #\d+ diff for/ });
  if (!region) return null;
  const path = region.getAttribute("aria-label")?.replace(/^PR #\d+ diff for /, "");
  const counter = within(scope).queryByRole("button", { name: "Previous chunk (K)" })?.previousElementSibling;
  return `${path} ${counter?.textContent ?? ""}`;
}

export const pickerShown = (scope: HTMLElement = rightPanel()) =>
  within(scope).queryByText("pick") !== null;

export function hints(scope: HTMLElement = rightPanel()): Record<string, string> {
  const found: Record<string, string> = {};
  for (const kbd of scope.querySelectorAll("kbd")) {
    const hint = kbd.parentElement;
    if (hint?.tagName !== "SPAN" || hint.lastElementChild?.tagName !== "SPAN") continue;
    const keys = [...hint.querySelectorAll("kbd")].map((k) => k.getAttribute("aria-label")?.replace("Shortcut: ", ""));
    found[keys.join(" ")] = hint.lastElementChild.textContent ?? "";
  }
  return found;
}

export function rowSign(content: string, scope: HTMLElement = rightPanel()): string | undefined {
  return within(scope).queryByText(content)?.previousElementSibling?.textContent ?? undefined;
}

export function useClock() {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-12-28T10:00:00Z"));
}

export const later = (ms = 1_000) => vi.setSystemTime(Date.now() + ms);
