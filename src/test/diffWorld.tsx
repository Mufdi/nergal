import { act, fireEvent, render, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { createStore, Provider } from "jotai";
import type { ReactNode } from "react";
import { expect, vi } from "vitest";
import { diffMetrics, diffProbe, type DiffViewport } from "@/components/diff/diffMetrics";
import { DiffView } from "@/components/plan/DiffView";

export const SESSION = "s-diff";
export const PATH = "src/a.ts";

export const numbered = (count: number, prefix = "line") =>
  Array.from({ length: count }, (_, i) => `${prefix} ${i + 1}`);

export const context = (lines: string[]) => lines.map((line) => ` ${line}`);
export const added = (lines: string[]) => lines.map((line) => `+${line}`);

export interface ChunkText {
  oldStart: number;
  newStart?: number;
  heading?: string;
  lines: string[];
}

export function chunkText({ oldStart, newStart = oldStart, heading, lines }: ChunkText): string[] {
  const marked = (sign: string) => lines.filter((line) => line.startsWith(sign)).length;
  const shared = marked(" ");
  const tail = heading ? ` ${heading}` : "";
  return [
    `@@ -${oldStart},${shared + marked("-")} +${newStart},${shared + marked("+")} @@${tail}`,
    ...lines,
  ];
}

export function fileDiff(path: string, ...chunks: ChunkText[]): string {
  return `${[`diff --git a/${path} b/${path}`, `--- a/${path}`, `+++ b/${path}`, ...chunks.flatMap(chunkText)].join("\n")}\n`;
}

export function newFileDiff(path: string, lines: string[]): string {
  return `${[
    `diff --git a/${path} b/${path}`,
    "new file mode 100644",
    "--- /dev/null",
    `+++ b/${path}`,
    `@@ -0,0 +1,${lines.length} @@`,
    ...added(lines),
  ].join("\n")}\n`;
}

/// Ten rows per chunk in unified view, so a chunk is 28 + 10 * 18 = 208 px high.
export function tenLineChunks(count: number): ChunkText[] {
  return Array.from({ length: count }, (_, i) => {
    const name = `c${i + 1}`;
    return {
      oldStart: i * 100 + 1,
      lines: [
        ...context(numbered(4, `${name} before`)),
        `-${name} old`,
        `+${name} new`,
        ...context(numbered(4, `${name} after`)),
      ],
    };
  });
}

interface MetricsOptions {
  height?: number;
  width?: number;
  windowHeight?: number;
  charWidth?: number;
}

export function installMetrics({
  height = 720,
  width = 800,
  windowHeight = 720,
  charWidth = 7,
}: MetricsOptions = {}) {
  const size: DiffViewport = { width, height };
  const observers = new Set<() => void>();
  const heights = new Map<string, number>();
  Object.defineProperty(window, "innerHeight", { configurable: true, value: windowHeight });
  vi.spyOn(diffMetrics, "viewport").mockImplementation(() => ({ ...size }));
  vi.spyOn(diffMetrics, "charWidth").mockImplementation(() => charWidth);
  vi.spyOn(diffMetrics, "itemHeight").mockImplementation(
    (el) => heights.get(el.getAttribute("data-diff-item") ?? "") ?? null,
  );
  vi.spyOn(diffMetrics, "observe").mockImplementation((_el, callback) => {
    observers.add(callback);
    return () => {
      observers.delete(callback);
    };
  });
  return {
    size,
    heights,
    blockRendered: vi.spyOn(diffProbe, "blockRendered"),
    resize: () => act(() => [...observers].forEach((callback) => callback())),
  };
}

export type DiffAnswer = string | ((filePath: string) => string | Promise<string>);

export function answerDiffs(answer: DiffAnswer) {
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command !== "get_file_diff" && command !== "get_commit_file_diff") return undefined;
    const { filePath } = args as { filePath: string };
    return { diff_text: typeof answer === "string" ? answer : await answer(filePath) };
  });
}

interface RenderOptions {
  diff: DiffAnswer;
  filePath?: string;
  sideBySide?: boolean;
}

export function renderInStore(ui: ReactNode, store = createStore()) {
  return { store, ...render(<Provider store={store}>{ui}</Provider>) };
}

export function renderDiff({ diff, filePath = PATH, sideBySide = false }: RenderOptions) {
  answerDiffs(diff);
  return renderInStore(<DiffView filePath={filePath} sessionId={SESSION} sideBySide={sideBySide} />);
}

export const rows = (root: ParentNode = document) =>
  [...root.querySelectorAll<HTMLElement>("[data-diff-row]")];

export const separators = (root: ParentNode = document) =>
  [...root.querySelectorAll<HTMLElement>('[data-diff-row="separator"]')];

export const lineTexts = (root: ParentNode = document) =>
  [...root.querySelectorAll<HTMLElement>("[data-diff-code]")].map((el) => el.textContent);

export const scroller = (root: ParentNode = document) =>
  root.querySelector<HTMLElement>("[data-diff-scroller]");

export const contentHeight = (root: ParentNode = document) =>
  root.querySelector<HTMLElement>("[data-diff-content]")?.style.height;

export async function painted(root: ParentNode = document) {
  await waitFor(() => expect(rows(root).length, "mounted [data-diff-row]").toBeGreaterThan(0));
}

export function scrollDiff(top: number, root: ParentNode = document) {
  const el = scroller(root);
  expect(el, "[data-diff-scroller]").not.toBeNull();
  act(() => {
    el!.scrollTop = top;
    fireEvent.scroll(el!);
  });
}

export function press(code: string, modifiers: { ctrlKey?: boolean } = {}) {
  fireEvent.keyDown(document.body, { code, ...modifiers });
}
