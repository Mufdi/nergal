// @vitest-environment happy-dom
import { createElement, act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (cmd: string) => (cmd === "scratchpad_read_tab" ? "text" : undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import { ScratchpadEditor } from "@/components/scratchpad/ScratchpadEditor";
import { mountedEditorIds } from "@/components/scratchpad/mountedEditors";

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

describe("ScratchpadEditor registers itself for scratchpad.editors", () => {
  it("is listed while mounted and released on unmount", async () => {
    await act(async () => {
      root.render(createElement(ScratchpadEditor, { tabId: "t1" }));
    });
    expect(mountedEditorIds()).toEqual(["t1"]);

    act(() => root.unmount());
    expect(mountedEditorIds()).toEqual([]);
    root = createRoot(host);
  });

  it("moves the registration when the tab changes", async () => {
    await act(async () => {
      root.render(createElement(ScratchpadEditor, { tabId: "t1" }));
    });
    await act(async () => {
      root.render(createElement(ScratchpadEditor, { tabId: "t2" }));
    });

    expect(mountedEditorIds()).toEqual(["t2"]);
  });
});
