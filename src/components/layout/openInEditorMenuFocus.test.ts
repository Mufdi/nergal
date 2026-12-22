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

import { OpenInEditorMenu } from "@/components/layout/OpenInEditorMenu";
import { OVERLAY_SELECTORS } from "@/lib/browser/overlayBlock";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";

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
  focusActive.mockClear();
  // Not "terminal", so the assertion proves the close moved the zone.
  appStore.set(focusZoneAtom, "panel");
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() =>
    root.render(
      createElement(
        Provider,
        { store: appStore },
        createElement(OpenInEditorMenu, { editors: EDITORS, preferredId: "zed", onSelect }),
      ),
    ),
  );
});

afterEach(() => {
  act(() => root.unmount());
  document.body.innerHTML = "";
});

const popup = () => document.querySelector<HTMLElement>(OVERLAY_SELECTORS.join(","));
const trigger = () => document.querySelector<HTMLElement>('[aria-label="Choose editor"]');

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

function expectTerminalFocused(): void {
  expect(popup()).toBeNull();
  expect(document.activeElement).not.toBe(trigger());
  expect(focusActive).toHaveBeenCalled();
  expect(appStore.get(focusZoneAtom)).toBe("terminal");
}

describe("open-in editor menu focus", () => {
  it("Escape in the editor menu returns focus to the terminal", async () => {
    await openMenu();

    await press("Escape");
    await settle();

    expectTerminalFocused();
  });

  it("Picking an editor returns focus to the terminal", async () => {
    await openMenu();

    await press("ArrowDown");
    await press("Enter");
    await settle();

    expect(onSelect.mock.calls).toEqual([["code"]]);
    expectTerminalFocused();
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
