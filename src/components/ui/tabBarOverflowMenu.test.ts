// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { createStore, Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { TabBar } from "@/components/ui/TabBar";
import { OVERLAY_SELECTORS } from "@/lib/browser/overlayBlock";
import { activeTabIdAtom, openTabAction } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLElement;
let root: Root;
let store: ReturnType<typeof createStore>;

beforeEach(() => {
  // happy-dom does no layout; the overflow button only renders when the strip is wider than its box.
  Object.defineProperty(HTMLElement.prototype, "scrollWidth", { configurable: true, get: () => 500 });
  store = createStore();
  store.set(activeSessionIdAtom, "s1");
  for (const name of ["alpha", "beta"]) {
    store.set(openTabAction, { tab: { id: name, type: "file", label: `${name}.ts`, data: { path: `${name}.ts` } }, isPinned: true });
  }
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root.render(createElement(Provider, { store }, createElement(TabBar))));
});

afterEach(() => {
  act(() => root.unmount());
  document.body.innerHTML = "";
  delete (HTMLElement.prototype as { scrollWidth?: number }).scrollWidth;
});

// Matching the native browser page's overlay list keeps the page from painting over the menu.
const popup = () => document.querySelector<HTMLElement>(OVERLAY_SELECTORS.join(","));

async function openMenu(): Promise<void> {
  const trigger = document.querySelector<HTMLElement>('[aria-label="Show all tabs"]');
  if (!trigger) throw new Error("trigger not rendered");
  await act(async () => trigger.click());
}

async function press(key: string): Promise<void> {
  await act(async () => {
    const target = document.activeElement ?? document.body;
    target.dispatchEvent(new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true }));
  });
}

describe("tab overflow menu", () => {
  it("closes on Escape", async () => {
    await openMenu();
    expect(popup()?.textContent).toContain("alpha.ts");

    await press("Escape");

    expect(popup()).toBeNull();
  });

  it("activates a tab with the arrow keys and Enter", async () => {
    act(() => store.set(activeTabIdAtom, "alpha"));
    // A synthetic click counts as a keyboard open, so focus starts on the first item.
    await openMenu();

    await press("ArrowDown");
    await press("Enter");

    expect(store.get(activeTabIdAtom)).toBe("beta");
    expect(popup()).toBeNull();
  });

  it("activates the clicked tab and closes", async () => {
    await openMenu();
    const item = [...(popup()?.querySelectorAll<HTMLElement>('[role="menuitem"], button') ?? [])].find(
      (el) => el.textContent === "alpha.ts",
    );

    await act(async () => item?.click());

    expect(store.get(activeTabIdAtom)).toBe("alpha");
    expect(popup()).toBeNull();
  });
});
