// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { OpenInEditorMenu } from "@/components/layout/OpenInEditorMenu";
import { OVERLAY_SELECTORS } from "@/lib/browser/overlayBlock";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const EDITORS = [
  { id: "zed", name: "Zed", command: "zed", available: true },
  { id: "code", name: "VS Code", command: "code", available: true },
];

let host: HTMLElement;
let root: Root;
const onSelect = vi.fn();

beforeEach(() => {
  onSelect.mockClear();
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root.render(createElement(OpenInEditorMenu, { editors: EDITORS, preferredId: "zed", onSelect })));
});

afterEach(() => {
  act(() => root.unmount());
  document.body.innerHTML = "";
});

// Matching the native browser page's overlay list keeps the page from painting over the menu.
const popup = () => document.querySelector<HTMLElement>(OVERLAY_SELECTORS.join(","));

async function openMenu(): Promise<void> {
  const trigger = document.querySelector<HTMLElement>('[aria-label="Choose editor"]');
  if (!trigger) throw new Error("trigger not rendered");
  await act(async () => trigger.click());
}

async function press(key: string): Promise<void> {
  await act(async () => {
    const target = document.activeElement ?? document.body;
    target.dispatchEvent(new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true }));
  });
}

describe("open-in editor menu", () => {
  it("closes on Escape", async () => {
    await openMenu();
    expect(popup()?.textContent).toContain("VS Code");

    await press("Escape");

    expect(popup()).toBeNull();
  });

  it("selects an editor with the arrow keys and Enter", async () => {
    // A synthetic click counts as a keyboard open, so focus starts on the first item.
    await openMenu();

    await press("ArrowDown");
    await press("Enter");

    expect(onSelect.mock.calls).toEqual([["code"]]);
    expect(popup()).toBeNull();
  });

  it("runs the clicked editor and closes", async () => {
    await openMenu();
    const item = [...(popup()?.querySelectorAll<HTMLElement>('[role="menuitem"], button') ?? [])].find(
      (el) => el.textContent === "VS Code",
    );

    await act(async () => item?.click());

    expect(onSelect.mock.calls).toEqual([["code"]]);
    expect(popup()).toBeNull();
  });
});
