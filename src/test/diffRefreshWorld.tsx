import { act, fireEvent, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { createStore } from "jotai";
import { expect, vi } from "vitest";
import { DiffView } from "@/components/plan/DiffView";
import { configAtom } from "@/stores/config";
import { fileMapAtom } from "@/stores/files";
import { activeSessionIdAtom } from "@/stores/workspace";
import { answerDiffs, PATH, renderInStore, SESSION } from "@/test/diffWorld";

interface RefreshableOptions {
  diff: string | (() => Promise<string>);
  filePath?: string;
  sideBySide?: boolean;
}

export function renderRefreshable({ diff, filePath = PATH, sideBySide = false }: RefreshableOptions) {
  let current = diff;
  let revision = 0;
  answerDiffs(() => (typeof current === "string" ? current : current()));
  const store = createStore();
  store.set(activeSessionIdAtom, SESSION);
  const view = renderInStore(
    <DiffView filePath={filePath} sessionId={SESSION} sideBySide={sideBySide} />,
    store,
  );
  const reads = () =>
    vi.mocked(invoke).mock.calls.filter(([command]) => command === "get_file_diff").length;

  async function touchFile() {
    const before = reads();
    await act(async () => {
      store.set(fileMapAtom, {
        [SESSION]: [{ path: filePath, tool: "Edit", timestamp: ++revision }],
      });
    });
    expect(reads(), "diff reads after the file changed").toBe(before + 1);
  }

  return {
    ...view,
    touchFile,
    async refreshWith(next: string) {
      current = next;
      await touchFile();
    },
    setTextScale(scale: number) {
      act(() => store.set(configAtom, { ...store.get(configAtom), panel_text_scale: scale }));
    },
  };
}

export function deferredDiffs() {
  const pending: { resolve: (diff: string) => void; reject: (error: string) => void }[] = [];
  return {
    read: () =>
      new Promise<string>((resolve, reject) => {
        pending.push({ resolve, reject });
      }),
    async answer(index: number, diff: string) {
      await act(async () => pending[index].resolve(diff));
    },
    async fail(index: number, error: string) {
      await act(async () => pending[index].reject(error));
    },
  };
}

export interface Point {
  node: Node;
  offset: number;
}

export function codeCell(
  text: string,
  side?: "old" | "new" | "unified",
  root: ParentNode = document,
): HTMLElement {
  const selector = side ? `[data-diff-code="${side}"]` : "[data-diff-code]";
  const cell = [...root.querySelectorAll<HTMLElement>(selector)].find(
    (el) => el.textContent === text,
  );
  expect(cell, `mounted code cell "${text.slice(0, 40)}" ${side ?? ""}`).toBeDefined();
  return cell!;
}

/// Walks the text nodes because syntax spans and word marks split a line.
export function charPoint(code: HTMLElement, offset: number): Point {
  const walker = document.createTreeWalker(code, NodeFilter.SHOW_TEXT);
  let left = offset;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const length = node.textContent!.length;
    if (left <= length) return { node, offset: left };
    left -= length;
  }
  throw new Error(`no character ${offset} in "${code.textContent}"`);
}

export const startOf = (text: string, side?: "old" | "new" | "unified") =>
  charPoint(codeCell(text, side), 0);

export const endOf = (text: string, side?: "old" | "new" | "unified") =>
  charPoint(codeCell(text, side), text.length);

export function drag(anchor: Point, focus: Point) {
  const pressed = anchor.node instanceof Element ? anchor.node : anchor.node.parentElement!;
  fireEvent.mouseDown(pressed);
  act(() => {
    window.getSelection()!.setBaseAndExtent(anchor.node, anchor.offset, focus.node, focus.offset);
    // happy-dom fires its own event before it records an upward direction.
    document.dispatchEvent(new Event("selectionchange"));
  });
}

export function dispatchCopy(): { text: string | undefined; prevented: boolean } {
  const written = new Map<string, string>();
  const event = new Event("copy", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", {
    value: {
      setData: (type: string, value: string) => written.set(type, value),
      getData: (type: string) => written.get(type) ?? "",
    },
  });
  act(() => {
    document.body.dispatchEvent(event);
  });
  return { text: written.get("text/plain"), prevented: event.defaultPrevented };
}

export const copySelection = () => dispatchCopy().text;

export const copySide = () =>
  document.querySelector("[data-diff-content]")?.getAttribute("data-copy-side");

export async function pressCopyDiff(): Promise<unknown[]> {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Copy diff" }));
  });
  return vi
    .mocked(invoke)
    .mock.calls.filter(([command]) => command === "terminal_clipboard_write")
    .map(([, args]) => args);
}
