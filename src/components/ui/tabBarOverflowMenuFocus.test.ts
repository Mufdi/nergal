// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const focusActive = vi.fn();

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive: (...args: unknown[]) => focusActive(...args),
}));

import { TabBar } from "@/components/ui/TabBar";
import { OVERLAY_SELECTORS } from "@/lib/browser/overlayBlock";
import { appStore } from "@/stores/jotaiStore";
import { activeTabIdAtom, openTabAction } from "@/stores/rightPanel";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom } from "@/stores/workspace";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLElement;
let panel: HTMLElement;
let root: Root;

beforeEach(() => {
  focusActive.mockClear();
  // happy-dom does no layout; the overflow button only renders when the strip is wider than its box.
  Object.defineProperty(HTMLElement.prototype, "scrollWidth", { configurable: true, get: () => 500 });
  appStore.set(activeSessionIdAtom, "s1");
  appStore.set(focusZoneAtom, "panel");
  for (const name of ["alpha", "beta"]) {
    appStore.set(openTabAction, {
      tab: { id: name, type: "file", label: `${name}.ts`, data: { path: `${name}.ts` } },
      isPinned: true,
    });
  }
  host = document.createElement("div");
  // Stands for the RightPanel card that holds the tab strip.
  panel = document.createElement("div");
  panel.setAttribute("data-focus-zone", "panel");
  panel.tabIndex = -1;
  host.appendChild(panel);
  document.body.appendChild(host);
  root = createRoot(panel);
  act(() => root.render(createElement(Provider, { store: appStore }, createElement(TabBar))));
});

afterEach(() => {
  act(() => root.unmount());
  document.body.innerHTML = "";
  delete (HTMLElement.prototype as { scrollWidth?: number }).scrollWidth;
});

const popup = () => document.querySelector<HTMLElement>(OVERLAY_SELECTORS.join(","));
const trigger = () => document.querySelector<HTMLElement>('[aria-label="Show all tabs"]');

// Base UI returns focus after the close, and the terminal is focused a frame later.
async function settle(): Promise<void> {
  for (let frame = 0; frame < 3; frame++) {
    await act(async () => {
      await new Promise((resolve) => requestAnimationFrame(resolve));
    });
  }
}

async function openMenu(): Promise<void> {
  await act(async () => trigger()?.click());
  await settle();
  expect(popup()).not.toBeNull();
}

async function press(key: string): Promise<void> {
  await act(async () => {
    const target = document.activeElement ?? document.body;
    target.dispatchEvent(new KeyboardEvent("keydown", { key, code: key, bubbles: true, cancelable: true }));
  });
}

// The open menu is modal: a real press lands on its backdrop, never on what is underneath.
async function pressOutside(focuses?: HTMLElement): Promise<void> {
  const backdrop = document.querySelector<HTMLElement>('[role="presentation"][data-base-ui-inert]');
  expect(backdrop).not.toBeNull();
  const init = { bubbles: true, cancelable: true, button: 0 };
  await act(async () => {
    backdrop?.dispatchEvent(new PointerEvent("pointerdown", { ...init, pointerType: "mouse" }));
    backdrop?.dispatchEvent(new MouseEvent("mousedown", init));
    backdrop?.dispatchEvent(new PointerEvent("pointerup", { ...init, pointerType: "mouse" }));
    backdrop?.dispatchEvent(new MouseEvent("mouseup", init));
    backdrop?.dispatchEvent(new MouseEvent("click", init));
    focuses?.focus();
  });
}

describe("tab overflow menu focus", () => {
  it("Escape in the tab overflow menu returns focus to the terminal", async () => {
    await openMenu();

    await press("Escape");
    await settle();

    expect(popup()).toBeNull();
    expect(document.activeElement).not.toBe(trigger());
    expect(focusActive).toHaveBeenCalled();
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("Picking a tab in the overflow menu does not leave focus on the trigger", async () => {
    act(() => appStore.set(activeTabIdAtom, "alpha"));
    await openMenu();

    await press("ArrowDown");
    await press("Enter");
    await settle();

    expect(popup()).toBeNull();
    expect(appStore.get(activeTabIdAtom)).toBe("beta");
    expect(document.activeElement).not.toBe(trigger());
    expect(panel.contains(document.activeElement)).toBe(true);
    expect(appStore.get(focusZoneAtom)).toBe("panel");
    expect(focusActive).not.toHaveBeenCalled();
  });

  it("A press outside that focuses nothing hands the keyboard to the terminal", async () => {
    await openMenu();

    await pressOutside();
    await settle();

    expect(popup()).toBeNull();
    expect(focusActive).toHaveBeenCalled();
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("A press outside on an input leaves the focus in the input", async () => {
    const input = document.body.appendChild(document.createElement("input"));
    await openMenu();

    await pressOutside(input);
    await settle();

    expect(popup()).toBeNull();
    expect(document.activeElement).toBe(input);
    expect(focusActive).not.toHaveBeenCalled();
    expect(appStore.get(focusZoneAtom)).toBe("panel");
  });
});
