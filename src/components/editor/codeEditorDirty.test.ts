// @vitest-environment happy-dom
import { createElement, act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { EditorView } from "@codemirror/view";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const FILE = Array.from({ length: 40 }, (_, i) => `const line${i + 1} = ${i + 1};`).join("\n");

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (cmd: string) => (cmd === "read_file_content" ? FILE : undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { CodeEditor } from "@/components/editor/CodeEditor";
import { FileTabEditor } from "@/components/editor/FileTabEditor";
import { appStore } from "@/stores/jotaiStore";
import { activeTabStateAtom, openTabAction, tabStateMapAtom } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";
import { openFileTab } from "@/lib/openFileTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLElement;
let root: Root;

beforeEach(() => {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

function view(): EditorView {
  const el = host.querySelector(".cm-editor");
  if (!(el instanceof HTMLElement)) throw new Error("editor not mounted");
  const v = EditorView.findFromDOM(el);
  if (!v) throw new Error("no EditorView");
  return v;
}

function typeOnLine6(text: string): void {
  const v = view();
  const at = v.state.doc.line(6).to;
  act(() => v.dispatch({ changes: { from: at, insert: text } }));
}

function eraseFromLine6(text: string): void {
  const v = view();
  const to = v.state.doc.line(6).to;
  act(() => v.dispatch({ changes: { from: to - text.length, to } }));
}

async function save(): Promise<void> {
  await act(async () => {
    document.dispatchEvent(new Event("nergal:save-file"));
  });
}

describe("An edit typed in the file view counts as unsaved", () => {
  it("reports dirty after a typed edit and clean after a save", async () => {
    const onDirtyChange = vi.fn();
    await act(async () => {
      root.render(createElement(CodeEditor, { filePath: "src/foo.ts", sessionId: "s1", gotoLine: 10, onDirtyChange }));
    });

    typeOnLine6(" EDITX");
    expect(onDirtyChange).toHaveBeenLastCalledWith(true);

    await save();
    expect(onDirtyChange).toHaveBeenLastCalledWith(false);
  });

  it("reports clean again when the edit is undone back to the saved text", async () => {
    const onDirtyChange = vi.fn();
    await act(async () => {
      root.render(createElement(CodeEditor, { filePath: "src/foo.ts", sessionId: "s1", gotoLine: null, onDirtyChange }));
    });

    typeOnLine6(" EDITX");
    expect(onDirtyChange).toHaveBeenLastCalledWith(true);
    eraseFromLine6(" EDITX");
    expect(onDirtyChange).toHaveBeenLastCalledWith(false);
  });
});

describe("Unsaved edits are never lost", () => {
  it("keeps an edited file tab at its line when a terminal link opens it at line 30", async () => {
    appStore.set(activeSessionIdAtom, "s1");
    appStore.set(tabStateMapAtom, {});
    appStore.set(openTabAction, {
      tab: { id: "file:src/foo.ts", type: "file", label: "foo.ts", data: { path: "src/foo.ts", sessionId: "s1", line: 10 } },
    });
    await act(async () => {
      root.render(
        createElement(Provider, { store: appStore },
          createElement(FileTabEditor, { tabId: "file:src/foo.ts", filePath: "src/foo.ts", sessionId: "s1", gotoLine: 10 })),
      );
    });

    typeOnLine6(" EDITX");
    expect(appStore.get(activeTabStateAtom).tabs[0].dirty).toBe(true);

    openFileTab({
      resolved: { path: "/work/proj/src/foo.ts", rel: "src/foo.ts", alias: "/work/proj/src/foo.ts", line: 30 },
      sessionId: "s1",
      line: 30,
    });

    const tabs = appStore.get(activeTabStateAtom).tabs;
    expect(tabs).toHaveLength(1);
    expect(tabs[0].data?.line).toBe(10);
    expect(view().state.doc.line(6).text).toContain(" EDITX");
  });
});
