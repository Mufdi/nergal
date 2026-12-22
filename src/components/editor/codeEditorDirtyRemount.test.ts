// @vitest-environment happy-dom
import { createElement, act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { EditorView } from "@codemirror/view";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const FILE = Array.from({ length: 40 }, (_, i) => `const line${i + 1} = ${i + 1};`).join("\n");

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { FileTabEditor } from "@/components/editor/FileTabEditor";
import { appStore } from "@/stores/jotaiStore";
import { openTabAction, tabStateMapAtom } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const TAB = "file:src/foo.ts";
let host: HTMLElement;
let root: Root;

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "read_file_content") return FILE;
    return cmd === "save_file_if_unchanged" ? { status: "written" } : undefined;
  });
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  appStore.set(tabStateMapAtom, {});
  for (const sid of ["s1", "s2"]) {
    appStore.set(activeSessionIdAtom, sid);
    appStore.set(openTabAction, {
      tab: { id: TAB, type: "file", label: "foo.ts", data: { path: "src/foo.ts", sessionId: sid, line: 10 } },
    });
  }
  appStore.set(activeSessionIdAtom, "s1");
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

function dirtyOf(sessionId: string): boolean | undefined {
  return appStore.get(tabStateMapAtom)[sessionId]?.tabs.find((t) => t.id === TAB)?.dirty;
}

async function mountEditor(): Promise<void> {
  await act(async () => {
    root.render(
      createElement(Provider, { store: appStore },
        createElement(FileTabEditor, { tabId: TAB, filePath: "src/foo.ts", sessionId: "s1", gotoLine: 10 })),
    );
  });
}

function typeEdit(): void {
  const el = host.querySelector(".cm-editor");
  if (!(el instanceof HTMLElement)) throw new Error("editor not mounted");
  const v = EditorView.findFromDOM(el);
  if (!v) throw new Error("no EditorView");
  act(() => v.dispatch({ changes: { from: v.state.doc.line(6).to, insert: " EDITX" } }));
}

const savedSessions = () =>
  invoke.mock.calls
    .filter(([cmd, args]) => cmd === "save_file_if_unchanged" && args.content.includes(" EDITX"))
    .map(([, args]) => args.sessionId);

describe("the unsaved marker follows the editor that holds the edit", () => {
  it("saves and clears the tab of its own session when the editor unmounts after a session switch", async () => {
    await mountEditor();
    typeEdit();
    expect(dirtyOf("s1")).toBe(true);

    appStore.set(activeSessionIdAtom, "s2");
    await act(async () => root.unmount());
    root = createRoot(host);

    expect(savedSessions()).toEqual(["s1"]);
    expect(dirtyOf("s1")).toBe(false);
    expect(dirtyOf("s2")).toBe(false);
  });

  it("resyncs a stale dirty flag when a clean editor mounts", async () => {
    appStore.set(tabStateMapAtom, (prev) => ({
      ...prev,
      s1: { ...prev.s1, tabs: prev.s1.tabs.map((t) => ({ ...t, dirty: true })) },
    }));

    await mountEditor();

    expect(dirtyOf("s1")).toBe(false);
  });
});
